//! A bounded direct Unit range. There is one PC for the entire iteration;
//! the counter is a lexical binding, not a fourth await or a mutable var.
mod accumulator;
mod parity;
#[cfg(test)]
mod tests;
use super::*;
use accumulator::{Accumulator, Writeback};
use parity::{Parity, SelectorProof};

const DENIED: &str =
    "expected one 0..N Unit range (1..8), a checked target schedule and a checked convergence";
const INDEX: Type = Type::Int(IntTy::I32);
const INT: Type = Type::Int(IntTy::I64);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Exit {
    Exhaust,
    Guarded {
        condition: ExprId,
        target: LoopId,
        step_offset: i64,
        exit_offset: i64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Effects {
    Observed { fault: (i64, i64), exit: Exit },
    Accumulated(Writeback),
    Parity(Parity),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ir::resumable) struct UnitRange {
    id: LoopId,
    bounds: [ExprId; 2],
    declarations: Vec<(String, ExprId)>,
    root_value: ExprId,
    index_use: ExprId,
    effects: Effects,
    stages: [Trace; 3],
    messages: Vec<(ExprId, String)>,
}

impl ContinuationPlan {
    pub(crate) fn is_unit_range(&self) -> bool {
        self.unit_range.is_some()
    }

    pub(crate) fn is_guarded_unit_range(&self) -> bool {
        self.unit_range.as_deref().is_some_and(|r| {
            matches!(
                &r.effects,
                Effects::Observed {
                    exit: Exit::Guarded { .. },
                    ..
                } | Effects::Accumulated(_)
            )
        })
    }

    pub(crate) fn is_unit_accumulator(&self) -> bool {
        self.unit_range
            .as_deref()
            .is_some_and(|r| matches!(&r.effects, Effects::Accumulated(_) | Effects::Parity(_)))
    }

    pub(in crate::ir) fn matches_unit_range(&self, p: &CheckedProject, worker: &FnDef) -> bool {
        let Some(proof) = self.unit_range.as_deref() else {
            return false;
        };
        if self.is_scheduled_unit_range()
            && !p
                .async_scheduled_for(&worker.key)
                .is_some_and(|s| s.child_key() == worker.key && s.matches_path(p))
        {
            return false;
        }
        let mut units = self.unit_sites().cloned();
        proof.stages.iter().all(|s| s.helpers_proved(p))
            && Self::for_unit_range(p, worker, |_| units.next().ok_or_else(|| DENIED.to_owned()))
                .is_ok_and(|fresh| &fresh == self)
    }

    pub(crate) fn for_unit_range(
        p: &CheckedProject,
        worker: &FnDef,
        mut pair: impl FnMut(&[Stmt]) -> Result<UnitAwait, String>,
    ) -> Result<Self, String> {
        let mut slots = vec![ResumeSlot::Task; 3];
        let selector = match worker.params.as_slice() {
            [(_, Type::Task), (_, Type::Task), (_, Type::Task), (_, Type::Arc(value))]
                if **value == INT =>
            {
                slots.push(ResumeSlot::RetainedArc);
                None
            }
            [(_, Type::Task), (_, Type::Task), (_, Type::Task)] => None,
            [(_, Type::Task), (_, Type::Task), (_, Type::Task), (_, Type::Task)] => {
                slots.push(ResumeSlot::Task);
                Some(SelectorProof::source(worker).ok_or(DENIED)?)
            }
            _ => return Err(DENIED.into()),
        };
        let src = &worker.body.as_ref().ok_or(DENIED)?.stmts;
        let ordinal = src
            .iter()
            .position(|s| matches!(s, Stmt::For { .. }))
            .ok_or(DENIED)?;
        let Stmt::For {
            start,
            end,
            var,
            body,
            ..
        } = &src[ordinal]
        else {
            return Err(DENIED.into());
        };
        let (ExprKind::Int(0), ExprKind::Int(trips)) = (&start.kind, &end.kind) else {
            return Err(DENIED.into());
        };
        if !(1..=MAX_RESUME_TRIPS).contains(trips)
            || [start, end].iter().any(|e| {
                p.types.get(e.id as usize) != Some(&INDEX)
                    || !matches!(p.resolutions.get(e.id as usize), Some(Res::None))
            })
        {
            return Err(DENIED.into());
        }
        let repeat = &body.stmts;
        let (guard, accumulator) = if selector.is_some() {
            (None, None)
        } else if matches!(src[..ordinal].last(), Some(Stmt::Let { mutable: true, .. })) {
            let mode = Accumulator::source(worker, src, ordinal, var, repeat).ok_or(DENIED)?;
            (Some(mode.guard()), Some(mode))
        } else {
            if slots.len() != 4 {
                return Err(DENIED.into());
            }
            let guard = match (ordinal, repeat.as_slice()) {
                (5, [_, _, _, Stmt::Expr(_)]) => None,
                (
                    4,
                    [_, _, _, Stmt::If {
                        then_block,
                        else_block: None,
                        ..
                    }, Stmt::Expr(_)],
                ) if matches!(then_block.stmts.as_slice(), [Stmt::Break(_)]) => Some(3),
                _ => return Err(DENIED.into()),
            };
            // Preserve exactly one intentional shadow: the signed counter
            // hides the saved root payload during the iteration, never a Task.
            let mut names = worker
                .params
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<BTreeSet<_>>();
            if names.len() != worker.params.len()
                || !straight(&mut names, &src[..ordinal])
                || !matches!(&src[3], Stmt::Let { name, .. } if name == var)
                || !straight(&mut names.clone(), &repeat[..3])
                || !straight(&mut names, &src[ordinal + 1..])
            {
                return Err(DENIED.into());
            }

            (guard, None)
        };

        let root = ResumeRegion::ROOT;
        let lexical = ResumeRegion::range(ordinal);
        let mut sites = Vec::with_capacity(3);
        let mut units = Vec::with_capacity(3);
        for (slot, (region, range, statements)) in [
            (root, 0..ordinal, &src[..ordinal]),
            (lexical, 0..repeat.len(), &repeat[..]),
            (root, ordinal + 1..src.len(), &src[ordinal + 1..]),
        ]
        .into_iter()
        .enumerate()
        {
            let wait = statements
                .first()
                .and_then(Self::await_binding)
                .ok_or(DENIED)?;
            let unit = pair(statements)?;
            let (slot, alternate) = match (selector, slot) {
                (Some(proof), 1) if proof.operand == unit.operand => (1, Some(proof.alternate())),
                (Some(_), 1) => return Err(DENIED.into()),
                (Some(_), 2) => (3, None),
                _ => (slot, None),
            };
            if unit.await_id != wait.id || worker.params[slot].0 != unit.binding {
                return Err(DENIED.into());
            }
            Self::push_captured_site(&mut sites, wait, region, range, slot, alternate)?;
            units.push(unit);
        }
        let [entry, iteration, last] = &mut sites[..] else {
            return Err(DENIED.into());
        };
        entry.edge = ResumeEdge::Jump(iteration.pc);
        iteration.edge = ResumeEdge::Repeat {
            again: iteration.pc,
            exit: last.pc,
        };
        let control = ResumeLoop {
            initializer: entry.pc,
            slot: 0,
            trips: *trips,
            break_at: guard,
        };
        let counter = Spill {
            binding: var.clone(),
            ty: INDEX,
            region: lexical,
            mutable: false,
        };
        let mut plan =
            Self::finish_regions(p, worker, slots, sites, Some((control, counter)), units)?;
        let [index, initial, tail @ ..] = plan.spills.as_slice() else {
            return Err(DENIED.into());
        };
        let (live, writable): (i64, i64) = match (accumulator, tail) {
            (None, [sum]) if selector.is_some() && sum.ty == INDEX => (7, 4),
            (None, [held, saved])
                if selector.is_none()
                    && held.ty == worker.params[3].1
                    && index.binding == saved.binding
                    && saved.ty == INT =>
            {
                (15, 0)
            }
            (Some(Accumulator::Byte), [held, sum])
                if held.ty == worker.params[3].1 && sum.ty == accumulator::BYTE =>
            {
                (15, 8)
            }
            (Some(Accumulator::Signed), [sum]) if sum.ty == INDEX => (7, 4),
            _ => return Err(DENIED.into()),
        };
        // Only the root accumulator may be written back on a successful
        // iteration. The self edge retains the counter, the exit drops it.
        let exit = live & !1;
        if index.region != lexical
            || index.ty != INDEX
            || initial.ty != Type::Bool
            || plan
                .spills
                .iter()
                .enumerate()
                .any(|(i, s)| s.mutable != (writable & (1 << i) != 0))
            || plan.spills[1..].iter().any(|s| s.region != root)
            || plan
                .sites
                .iter()
                .zip([
                    (0, live, 0, live),
                    (live, 0, writable, exit),
                    (exit, 0, 0, exit),
                ])
                .any(|(s, m)| {
                    let expected = selector
                        .filter(|_| s.pc.number() == 2)
                        .map(SelectorProof::alternate);
                    s.alternate_task != expected
                        || (
                            s.incoming_mask,
                            s.new_spill_mask,
                            s.writeback_mask,
                            s.outgoing_mask,
                        ) != m
                })
        {
            return Err(DENIED.into());
        }
        let cache = executable_body(p, worker)
            .map_err(|e| e.to_string())?
            .ok_or(DENIED)?;
        let proof = UnitRange::inspect(p, worker, &plan, cache, ordinal, accumulator, selector)
            .ok_or(DENIED)?;
        let fresh =
            Body::lower(p, worker.body.as_ref().ok_or(DENIED)?).map_err(|e| e.to_string())?;
        if UnitRange::inspect(p, worker, &plan, &fresh, ordinal, accumulator, selector).as_ref()
            != Some(&proof)
        {
            return Err("stale checked Unit range".into());
        }
        plan.unit_range = Some(Box::new(proof));
        Ok(plan)
    }
}

impl UnitRange {
    fn inspect(
        p: &CheckedProject,
        worker: &FnDef,
        plan: &ContinuationPlan,
        body: &Body,
        ordinal: usize,
        accumulator: Option<Accumulator>,
        selector: Option<SelectorProof>,
    ) -> Option<Self> {
        let [first, step, last] = plan.sites.as_slice() else {
            return None;
        };
        let control = plan.counted_loop.as_ref()?;
        let Statement::Range {
            id,
            binding: counter,
            bounds,
            body: iteration,
        } = &body.instructions.get(ordinal)?.op
        else {
            return None;
        };
        if body.instructions.len() != last.range.end
            || iteration.instructions.len() != step.range.end
            || counter != &plan.spills[0].binding
            || bounds.integer != Integer::Signed(IntTy::I32)
            || !matches!(bounds.start.kind, ExprKind::Int(0))
            || !matches!(bounds.end.kind,ExprKind::Int(n) if n==control.trips)
        {
            return None;
        }

        let mut stages: [Trace; 3] = std::array::from_fn(|_| Trace::default());
        let (root_value, index_use, effects) = if let Some(proof) = selector {
            proof.inspect(p, worker, plan, body, &mut stages)?
        } else if let Some(mode) = accumulator {
            mode.inspect(p, worker, plan, body, &mut stages)?
        } else {
            let [enter, each, finish] = &mut stages;
            let (start, [owner, initial, prefix @ ..]) =
                projection(p, worker, plan, first, body, enter)?
            else {
                return None;
            };
            let (ready, [temporary, effects @ ..]) = projection(p, worker, plan, step, body, each)?
            else {
                return None;
            };
            let (done, [must, output]) = projection(p, worker, plan, last, body, finish)? else {
                return None;
            };
            let (held, clone) = binding(owner)?;
            let (saved, read) = binding(initial)?;
            let (local, copy) = binding(temporary)?;
            if saved != counter
                || start != plan.spills[1].binding
                || held != plan.spills[2].binding
                || local == counter
                || local == held
                || ready == counter
            {
                return None;
            }
            enter.arc(p, clone, "Clone", &worker.params[3].0)?;
            enter.arc(p, read, "Get", held)?;
            each.arc(p, copy, "Clone", held)?;
            finish.range_converge(p, eval(must)?, start, done, saved, held)?;
            let (index_use, fault, exit) = match (control.break_at, prefix, effects) {
                (None, [message], [observe]) => {
                    enter.print(p, eval(message)?)?;
                    let (index, fault) =
                        each.range_effect(p, eval(observe)?, counter, local, ready, false)?;
                    finish.print_local(p, eval(output)?, saved)?;
                    (index, fault, Exit::Exhaust)
                }
                (Some(at), [], [branch, suffix]) => {
                    let target = step.loop_break_target(body, at)?;
                    let Statement::Branch { condition, .. } = &branch.op else {
                        return None;
                    };
                    if target != *id || at != 3 {
                        return None;
                    }
                    let (index, fault) =
                        each.range_effect(p, condition, counter, local, ready, true)?;
                    let step_offset = each.range_offset(p, eval(suffix)?, counter, IntTy::I32)?;
                    let exit_offset = finish.range_offset(p, eval(output)?, saved, IntTy::I64)?;
                    (
                        index,
                        fault,
                        Exit::Guarded {
                            condition: condition.id,
                            target,
                            step_offset,
                            exit_offset,
                        },
                    )
                }
                _ => return None,
            };
            (read.id, index_use, Effects::Observed { fault, exit })
        };
        let bounds = [bounds.start.id, bounds.end.id];
        stages[0].ids.extend(bounds);
        let messages = graph::checked_messages(p, body, &stages)?;
        let mut declarations = Vec::new();
        for site in &plan.sites {
            for op in site.instructions(body)? {
                if let Some((name, init)) = binding(op) {
                    declarations.push((name.to_owned(), init.id));
                }
            }
        }
        Some(Self {
            id: *id,
            bounds,
            declarations,
            root_value,
            index_use,
            effects,
            stages,
            messages,
        })
    }
}
