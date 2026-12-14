use super::*;
use std::{cell::Cell, collections::VecDeque};

struct Step {
    reads: u128,
    writes: u128,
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

struct RangeRegion {
    header: usize,
    exit: usize,
}

fn bit(reg: Reg) -> u128 {
    1u128 << reg.index()
}

/// Only the checked counted step can create a backward edge. A must-write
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
        let params = (1u128 << self.params) - 1;
        let (regions, hidden) = self.range_regions()?;
        if hidden & params != 0 {
            return None;
        }
        let mut steps = Vec::with_capacity(self.ops.len());
        for pc in 0..self.ops.len() {
            let step = self.check_op(project, pc, hidden)?;
            for next in step.successors(pc) {
                if next >= self.ops.len()
                    || (next <= pc && !matches!(self.ops[pc], Op::RangeNext { .. }))
                {
                    return None;
                }
                for region in &regions {
                    let contains = |at| (region.header..region.exit).contains(&at);
                    if contains(next)
                        && !contains(pc)
                        && !(next == region.header && pc + 1 == region.header)
                    {
                        return None; // no path may skip a range setup or test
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
            let assigned = incoming[pc]? | steps[pc].writes;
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

    fn range_regions(&self) -> Option<(Vec<RangeRegion>, u128)> {
        let mut regions = Vec::new();
        let mut nesting = Vec::new();
        let mut hidden = 0;
        for (pc, op) in self.ops.iter().enumerate() {
            match *op {
                Op::RangeStart { cursor, limit, .. } => {
                    if self.kinds.get(cursor.index()) != Some(&Kind::Integer)
                        || self.kinds.get(limit.index()) != Some(&Kind::Integer)
                        || cursor == limit
                        || hidden & (bit(cursor) | bit(limit)) != 0
                        || !matches!(self.ops.get(pc+1), Some(Op::RangeCheck {
                            cursor: c, limit: l, ..
                        }) if *c == cursor && *l == limit)
                    {
                        return None;
                    }
                    hidden |= bit(cursor) | bit(limit);
                }
                Op::RangeCheck {
                    cursor,
                    limit,
                    exit,
                    ..
                } => {
                    if pc + 1 >= exit
                        || exit >= self.ops.len()
                        || !matches!(self.ops.get(pc.checked_sub(1)?), Some(Op::RangeStart {
                            cursor: c, limit: l, ..
                        }) if *c == cursor && *l == limit)
                    {
                        return None;
                    }
                    while nesting.last().is_some_and(|&end| end <= pc) {
                        nesting.pop();
                    }
                    if nesting.last().is_some_and(|&end| exit >= end) {
                        return None; // guarded intervals must nest or be disjoint
                    }
                    nesting.push(exit);
                    regions.push(RangeRegion { header: pc, exit });
                }
                Op::RangeNext { header } => {
                    if header >= pc
                        || !matches!(self.ops.get(header),
                        Some(Op::RangeCheck { exit, .. }) if pc + 1 == *exit)
                    {
                        return None;
                    }
                }
                _ => {}
            }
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
        let wrote = match self.ops[pc] {
            Op::Statement(_) | Op::EndStatement => None,
            Op::Const(dst, bits) => {
                if kind(dst)? == Kind::Bool && !matches!(bits, 0 | 1) {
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
            Op::Unary {
                dst,
                operator,
                input,
            } => {
                let expected = match operator {
                    UnOp::Neg => Kind::Integer,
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
                ..
            } => {
                let input = read(left)?;
                if read(right)? != input {
                    return None;
                }
                let output = match (operator, input) {
                    (
                        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod,
                        Kind::Integer,
                    ) => Kind::Integer,
                    (BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, Kind::Integer)
                    | (BinOp::Eq | BinOp::Ne, _) => Kind::Bool,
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
                if read(start)? != Kind::Integer || read(end)? != Kind::Integer {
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
                if read(cursor)? != Kind::Integer || read(limit)? != Kind::Integer {
                    return None;
                }
                target = Some(exit);
                None
            }
            Op::RangeNext { header } => {
                let Op::RangeCheck { cursor, .. } = *self.ops.get(header)? else {
                    return None;
                };
                if read(cursor)? != Kind::Integer {
                    return None;
                }
                target = Some(header);
                fallthrough = false;
                range_writes = bit(cursor);
                None
            }
            Op::Call {
                dst,
                module,
                ref name,
                ref args,
                ..
            } => {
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
            target,
            fallthrough,
        })
    }
}
