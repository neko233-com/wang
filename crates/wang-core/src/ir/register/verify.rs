use super::*;
use std::{cell::Cell, collections::VecDeque};

struct Step {
    reads: u128,
    writes: u128,
    kills: u128,
    target: Option<usize>,
    fallthrough: bool,
}

impl Step {
    fn successors(&self, pc: usize) -> impl Iterator<Item = usize> {
        self.target
            .into_iter()
            .chain(self.fallthrough.then_some(pc + 1))
    }
}

struct LoopRegion {
    header: usize,
    check: usize,
    exit: usize,
    range: Option<(Reg, Reg)>,
}

impl LoopRegion {
    fn range_reads(&self, pc: usize, op: &Op) -> u128 {
        let Some((cursor, limit)) = self.range else { return 0; };
        if pc == self.header {
            return bit(cursor) | bit(limit); // this range's checked guard
        }
        if !(self.header + 1..self.exit).contains(&pc) {
            return 0;
        }
        // The limit is private to the guard. The only source-visible
        // cursor access is a snapshot into an ordinary register inside
        // this exact loop body, including a lexically nested body.
        match op {
            Op::Copy(_, source) if *source == cursor => bit(cursor),
            Op::LoopNext { header } if *header == self.header => bit(cursor),
            _ => 0,
        }
    }
}

fn bit(reg: Reg) -> u128 {
    1u128 << reg.index()
}

/// Only the matching latch of a closed checked loop can create a backward edge. A must-write
/// fixed point then checks reads against every incoming path, not just the
/// first predecessor or the source's lexical order.
impl Program {
    pub(super) fn verify(&self, project: &CheckedProject) -> bool {
        self.verify_inner(project).is_some()
    }

    fn verify_inner(&self, project: &CheckedProject) -> Option<()> {
        if self.ops.is_empty()
            || self.ops.len() > MAX_OPS
            || self.kinds.len() > MAX_REGISTERS
            || self.params > MAX_ARGS
            || self.params > self.kinds.len()
        {
            return None;
        }
        // Keep the first conversion tier free of calls, backedges and numeric
        // failure paths. No existing no-cast program changes eligibility.
        if self.ops.iter().any(|op| matches!(op, Op::CastInteger { .. }))
            && self.ops.iter().any(|op| matches!(op,
                Op::Call { .. } | Op::RangeStart { .. } | Op::RangeCheck { .. }
                | Op::WhileHead { .. } | Op::WhileCheck { .. } | Op::LoopNext { .. }
                | Op::Binary { operator: BinOp::Div | BinOp::Mod, .. }))
        {
            return None;
        }
        let params = (1u128 << self.params) - 1;
        let (regions, hidden) = self.loop_regions()?;
        if hidden & params != 0 {
            return None;
        }
        let mut steps = Vec::with_capacity(self.ops.len());
        for pc in 0..self.ops.len() {
            let step = self.check_op(project, pc, hidden)?;
            let range_reads = step.reads & hidden;
            if range_reads != 0 {
                let allowed = regions.iter().fold(0, |bits, region| {
                    bits | region.range_reads(pc, &self.ops[pc])
                });
                if range_reads & !allowed != 0 {
                    return None;
                }
            }
            for next in step.successors(pc) {
                if next >= self.ops.len()
                    || (next <= pc && !matches!(self.ops[pc], Op::LoopNext { .. }))
                {
                    return None;
                }
                for region in &regions {
                    let contains = |at| (region.header..region.exit).contains(&at);
                    if contains(next)
                        && !contains(pc)
                        && !(next == region.header && pc + 1 == region.header)
                    {
                        return None; // entry cannot skip a setup or guard
                    }
                    if (region.header..region.check).contains(&pc) && next > region.check {
                        return None; // a while guard must finish at its own check
                    }
                    if contains(pc) && next > region.exit {
                        return None; // a lexical loop cannot jump past its exit
                    }
                }
            }
            steps.push(step);
        }

        let mut incoming = vec![None; self.ops.len()];
        incoming[0] = Some(params);
        let mut queued = vec![false; self.ops.len()];
        queued[0] = true;
        let mut pending = VecDeque::from([0]);
        while let Some(pc) = pending.pop_front() {
            queued[pc] = false;
            let assigned = (incoming[pc]? & !steps[pc].kills) | steps[pc].writes;
            for next in steps[pc].successors(pc) {
                let old = incoming[next];
                let intersection = old.map_or(assigned, |prior| prior & assigned);
                // After the first visit a mask can only lose bits. Each PC
                // needs at most MAX_REGISTERS + 1 visits that change a mask.
                if old != Some(intersection) {
                    incoming[next] = Some(intersection);
                    if !queued[next] {
                        queued[next] = true;
                        pending.push_back(next);
                    }
                }
            }
        }
        for (step, input) in steps.iter().zip(incoming) {
            if step.reads & !input? != 0 {
                return None;
            }
        }
        Some(())
    }

    fn loop_regions(&self) -> Option<(Vec<LoopRegion>, u128)> {
        let mut regions = Vec::new();
        let mut nesting = Vec::new();
        let mut hidden = 0;
        for (pc, op) in self.ops.iter().enumerate() {
            let (check, exit, range) = match *op {
                Op::RangeStart { cursor, limit, .. } => {
                    if self.kinds.get(cursor.index()) != Some(&Kind::SIGNED64)
                        || self.kinds.get(limit.index()) != Some(&Kind::SIGNED64)
                        || cursor == limit
                        || hidden & (bit(cursor) | bit(limit)) != 0
                        || !matches!(self.ops.get(pc+1), Some(Op::RangeCheck {
                            cursor: c, limit: l, ..
                        }) if *c == cursor && *l == limit)
                    {
                        return None;
                    }
                    hidden |= bit(cursor) | bit(limit);
                    continue;
                }
                Op::RangeCheck {
                    cursor,
                    limit,
                    exit,
                    ..
                } => {
                    if !matches!(self.ops.get(pc.checked_sub(1)?), Some(Op::RangeStart {
                        cursor: c, limit: l, ..
                    }) if *c == cursor && *l == limit)
                    {
                        return None;
                    }
                    (pc, exit, Some((cursor, limit)))
                }
                Op::WhileHead { check, exit, .. } => {
                    if check <= pc
                        || !matches!(self.ops.get(check), Some(Op::WhileCheck {
                        header, ..
                    }) if *header == pc)
                    {
                        return None;
                    }
                    for instruction in &self.ops[pc + 1..check] {
                        if !matches!(
                            instruction,
                            Op::Const(..)
                                | Op::Copy(..)
                                | Op::Unary { .. }
                                | Op::Binary { .. }
                                | Op::If { .. }
                                | Op::Jump(_)
                                | Op::Call { .. }
                        ) {
                            return None; // only forward scalar evaluation in a guard
                        }
                    }
                    (check, exit, None)
                }
                Op::WhileCheck { header, .. } => {
                    if !matches!(self.ops.get(header),
                        Some(Op::WhileHead { check, .. }) if *check == pc)
                    {
                        return None;
                    }
                    continue;
                }
                Op::LoopNext { header } => {
                    if header >= pc
                        || !matches!(self.ops.get(header),
                        Some(Op::RangeCheck { exit, .. } | Op::WhileHead { exit, .. })
                            if pc + 1 == *exit)
                    {
                        return None;
                    }
                    continue;
                }
                _ => continue,
            };
            if check + 1 >= exit || exit >= self.ops.len() {
                return None;
            }
            while nesting.last().is_some_and(|&end| end <= pc) {
                nesting.pop();
            }
            if nesting.last().is_some_and(|&end| exit >= end) {
                return None; // guarded intervals must nest or be disjoint
            }
            nesting.push(exit);
            regions.push(LoopRegion {
                header: pc,
                check,
                exit,
                range,
            });
        }
        Some((regions, hidden))
    }

    fn check_op(&self, project: &CheckedProject, pc: usize, hidden: u128) -> Option<Step> {
        let kind = |reg: Reg| self.kinds.get(reg.index()).copied();
        let reads = Cell::new(0);
        let read = |reg: Reg| {
            let ty = kind(reg)?;
            reads.set(reads.get() | bit(reg));
            Some(ty)
        };
        let mut fallthrough = true;
        let mut target = None;
        let mut range_writes = 0;
        let mut kills = 0;
        let wrote = match self.ops[pc] {
            Op::Statement(_) | Op::EndStatement => None,
            Op::Const(dst, bits) => {
                if !kind(dst)?.canonical(bits) {
                    return None;
                }
                Some(dst)
            }
            Op::Copy(dst, src) => {
                if kind(dst)? != read(src)? {
                    return None;
                }
                Some(dst)
            }
            Op::CastInteger { dst, input } => {
                read(input)?.integer()?;
                kind(dst)?.integer()?;
                Some(dst)
            }
            Op::Unary {
                dst,
                operator,
                input,
            } => {
                let expected = match operator {
                    UnOp::Neg => Kind::SIGNED64,
                    UnOp::Not => Kind::Bool,
                };
                if read(input)? != expected || kind(dst)? != expected {
                    return None;
                }
                Some(dst)
            }
            Op::Binary {
                dst,
                operator,
                left,
                right,
                width,
                ..
            } => {
                let input = read(left)?;
                if read(right)? != input {
                    return None;
                }
                let output = match (operator, input, width) {
                    (
                        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod,
                        Kind::Integer(kind),
                        Some(width),
                    ) if kind == width => input,
                    (BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, Kind::Integer(_), None)
                    | (BinOp::Eq | BinOp::Ne, _, None) => Kind::Bool,
                    _ => return None,
                };
                if kind(dst)? != output {
                    return None;
                }
                Some(dst)
            }
            Op::If {
                input,
                target: next,
                ..
            } => {
                if read(input)? != Kind::Bool {
                    return None;
                }
                target = Some(next);
                None
            }
            Op::Jump(next) => {
                fallthrough = false;
                target = Some(next);
                None
            }
            Op::RangeStart {
                cursor,
                limit,
                start,
                end,
            } => {
                if read(start)? != Kind::SIGNED64 || read(end)? != Kind::SIGNED64 {
                    return None;
                }
                range_writes = bit(cursor) | bit(limit);
                None
            }
            Op::RangeCheck {
                cursor,
                limit,
                exit,
                ..
            } => {
                if read(cursor)? != Kind::SIGNED64 || read(limit)? != Kind::SIGNED64 {
                    return None;
                }
                target = Some(exit);
                None
            }
            Op::WhileHead { check, .. } => {
                let Op::WhileCheck { input, .. } = *self.ops.get(check)? else {
                    return None;
                };
                if kind(input)? != Kind::Bool {
                    return None;
                }
                // The check must receive a fresh result on every guard path,
                // not a Bool left over from before the header or last turn.
                kills = bit(input);
                None
            }
            Op::WhileCheck { header, input } => {
                let Op::WhileHead { exit, .. } = *self.ops.get(header)? else {
                    return None;
                };
                if read(input)? != Kind::Bool {
                    return None;
                }
                target = Some(exit);
                None
            }
            Op::LoopNext { header } => {
                match *self.ops.get(header)? {
                    Op::RangeCheck { cursor, .. } => {
                        if read(cursor)? != Kind::SIGNED64 {
                            return None;
                        }
                        range_writes = bit(cursor);
                    }
                    Op::WhileHead { .. } => {}
                    _ => return None,
                }
                target = Some(header);
                fallthrough = false;
                None
            }
            Op::Call {
                dst,
                module,
                ref name,
                ref args,
                ref source_file,
                ..
            } => {
                if let Some((caller, alias)) = source_file {
                    if !source_file_call_matches(project, *caller, module, alias, name) {
                        return None;
                    }
                }
                let function = project.functions.get(&format!("m{module}::{name}"))?;
                let (params, returned) = signature(function)?;
                if params.len() != args.len() || kind(dst)? != returned {
                    return None;
                }
                for (&reg, expected) in args.iter().zip(params) {
                    if read(reg)? != expected {
                        return None;
                    }
                }
                Some(dst)
            }
            Op::Return(reg) => {
                if read(reg)? != self.result {
                    return None;
                }
                fallthrough = false;
                None
            }
        };
        let writes = wrote.map_or(0, bit);
        if writes & hidden != 0 {
            return None;
        }
        Some(Step {
            reads: reads.get(),
            writes: writes | range_writes,
            kills,
            target,
            fallthrough,
        })
    }
}
