//! A single three-PC range can select between two captures without
//! executing Wang while parked. This is evidence for one lexical match,
//! not a general conversion from match expressions to Task outcomes.
use super::*;
use crate::ir::{StoreValue, Update};

// A packed schedule does not describe its predicate or authorize a parent.
// Keep both induction reads of the short-circuit form independently bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    Even {
        remainder: ExprId,
        cursor: ExprId,
        divisor: ExprId,
        zero: ExprId,
    },
    Tail {
        not: ExprId,
        less: ExprId,
        cursor: ExprId,
        two: ExprId,
        at_most: ExprId,
        again: ExprId,
        three: ExprId,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SelectorProof {
    pub(super) operand: ExprId,
    subject: ExprId,
    decision: Decision,
    // true, left, false, right (source order, not bitmap order).
    arms: [ExprId; 4],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Parity {
    selector: SelectorProof,
    write: accumulator::Write,
    magnitude: i64,
}

impl ContinuationPlan {
    /// A single expression may receive provisional Unit typing so that
    /// its terminal projection can be checked. This grants no launch or
    /// delivery permission. Admission rederives the entire proof below.
    pub(crate) fn unit_selector_candidate(worker: &FnDef) -> Option<ExprId> {
        Some(SelectorProof::source(worker)?.operand)
    }

    pub(crate) fn scheduled_unit_candidate(worker: &FnDef) -> bool {
        SelectorProof::source(worker).is_some_and(|s| s.scheduled())
    }

    pub(crate) fn is_scheduled_unit_range(&self) -> bool {
        self.unit_range
            .as_deref()
            .is_some_and(|r| matches!(&r.effects, Effects::Parity(p) if p.selector.scheduled()))
    }

    /// Admission already proved the full checked program. On a wake
    /// bind only this PC and this operand. No user predicate is evaluated.
    pub(crate) fn unit_operand_matches(
        &self,
        pc: ResumePc,
        worker: &FnDef,
        operand: &Expr,
    ) -> bool {
        let (Some(site), Some(unit)) = (self.site(pc), self.unit_site(pc)) else {
            return false;
        };
        if site.pc != pc
            || site.await_id != unit.await_id
            || unit.operand != operand.id
            || !matches!(worker.params.get(site.task_slot),Some((name,Type::Task)) if name==&unit.binding)
        {
            return false;
        }
        let parity = self.unit_range.as_deref().and_then(|r| match &r.effects {
            Effects::Parity(proof) => Some(proof),
            _ => None,
        });
        if let Some(proof) = parity.filter(|_| pc.number() == 2) {
            return site.task_slot == 1
                && site.alternate_task == Some(proof.selector.alternate())
                && self.spills.first().is_some_and(|i| {
                    SelectorProof::parse(worker, &i.binding, operand) == Some(proof.selector)
                });
        }
        site.alternate_task.is_none()
            && matches!(&operand.kind,ExprKind::Ident(name) if *name==unit.binding)
    }
}

impl SelectorProof {
    fn scheduled(self) -> bool {
        matches!(self.decision, Decision::Tail { .. })
    }

    pub(super) fn alternate(self) -> AlternateTask {
        AlternateTask {
            slot: 2,
            iterations: if self.scheduled() { 0b0011 } else { 0b1010 },
        }
    }

    fn trace(self, ids: &mut Vec<ExprId>) -> ExprId {
        ids.push(self.subject);
        let index = match self.decision {
            Decision::Even {
                remainder,
                cursor,
                divisor,
                zero,
            } => {
                ids.extend([remainder, cursor, divisor, zero]);
                cursor
            }
            Decision::Tail {
                not,
                less,
                cursor,
                two,
                at_most,
                again,
                three,
            } => {
                ids.extend([not, less, cursor, two, at_most, again, three]);
                cursor
            }
        };
        ids.extend(self.arms);
        index
    }

    pub(super) fn source(worker: &FnDef) -> Option<Self> {
        if !worker.is_async
            || worker.ret != Type::Void
            || worker.params.len() != 4
            || !worker.params.iter().all(|(_, ty)| *ty == Type::Task)
        {
            return None;
        }
        let src = &worker.body.as_ref()?.stmts;
        let [_, _, Stmt::Expr(_), Stmt::Let {
            name: sum,
            mutable: true,
            ty: None,
            ..
        }, Stmt::Expr(_), Stmt::For {
            var,
            start,
            end,
            body,
            ..
        }, _, _, Stmt::Expr(_), Stmt::Expr(_)] = &src[..]
        else {
            return None;
        };
        let [_, _, _, Stmt::Assign { .. }, Stmt::Expr(_), Stmt::Expr(_)] = &body.stmts[..] else {
            return None;
        };
        if !matches!(start.kind, ExprKind::Int(0)) || !matches!(end.kind, ExprKind::Int(4)) {
            return None;
        }
        let mut root = worker
            .params
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<BTreeSet<_>>();
        if root.len() != 4 || !straight(&mut root, &src[..3]) || !root.insert(sum.as_str()) {
            return None;
        }
        let mut iteration = root.clone();
        if !iteration.insert(var.as_str())
            || !straight(&mut iteration, &body.stmts[..3])
            || !straight(&mut root, &src[6..])
        {
            return None;
        }
        let ExprKind::Await(operand) = &ContinuationPlan::await_binding(&body.stmts[0])?.kind
        else {
            return None;
        };
        Self::parse(worker, var, operand)
    }

    fn parse(worker: &FnDef, index: &str, e: &Expr) -> Option<Self> {
        let [_, (left, Type::Task), (right, Type::Task), _] = &worker.params[..] else {
            return None;
        };
        let plan = MatchPlan::lower(e)?;
        let mut arms = plan.arms();
        let (yes, no) = (arms.next()?, arms.next()?);
        let (PatternPlan::Constant(t), PatternPlan::Constant(f)) = (yes.pattern, no.pattern) else {
            return None;
        };
        if left == right
            || arms.next().is_some()
            || yes.guard.is_some()
            || no.guard.is_some()
            || !matches!(t.kind, ExprKind::Bool(true))
            || !matches!(f.kind, ExprKind::Bool(false))
            || !matches!(&yes.result.kind,ExprKind::Ident(name) if name==left)
            || !matches!(&no.result.kind,ExprKind::Ident(name) if name==right)
        {
            return None;
        }
        let cursor_is = |e: &Expr| matches!(&e.kind,ExprKind::Ident(name) if name==index);
        let decision = match &plan.subject.kind {
            ExprKind::Binary {
                op: BinOp::Eq,
                left: rem,
                right: zero,
            } => {
                let ExprKind::Binary {
                    op: BinOp::Mod,
                    left: cursor,
                    right: two,
                } = &rem.kind
                else {
                    return None;
                };
                if !matches!(zero.kind, ExprKind::Int(0))
                    || !matches!(two.kind, ExprKind::Int(2))
                    || !cursor_is(cursor)
                {
                    return None;
                }
                Decision::Even {
                    remainder: rem.id,
                    cursor: cursor.id,
                    divisor: two.id,
                    zero: zero.id,
                }
            }
            ExprKind::Binary {
                op: BinOp::And,
                left: not,
                right: last,
            } => {
                let ExprKind::Unary {
                    op: UnOp::Not,
                    expr: less,
                } = &not.kind
                else {
                    return None;
                };
                let ExprKind::Binary {
                    op: BinOp::Lt,
                    left: cursor,
                    right: two,
                } = &less.kind
                else {
                    return None;
                };
                let ExprKind::Binary {
                    op: BinOp::Le,
                    left: again,
                    right: three,
                } = &last.kind
                else {
                    return None;
                };
                if !cursor_is(cursor)
                    || !cursor_is(again)
                    || cursor.id == again.id
                    || !matches!(two.kind, ExprKind::Int(2))
                    || !matches!(three.kind, ExprKind::Int(3))
                {
                    return None;
                }
                Decision::Tail {
                    not: not.id,
                    less: less.id,
                    cursor: cursor.id,
                    two: two.id,
                    at_most: last.id,
                    again: again.id,
                    three: three.id,
                }
            }
            _ => return None,
        };
        Some(Self {
            operand: e.id,
            subject: plan.subject.id,
            decision,
            arms: [t.id, yes.result.id, f.id, no.result.id],
        })
    }

    fn checked(self, p: &CheckedProject, worker: &FnDef, index: &str, e: &Expr) -> Option<()> {
        if Self::parse(worker, index, e)? != self
            || p.types.get(e.id as usize) != Some(&Type::Task)
            || !matches!(p.resolutions.get(e.id as usize), Some(Res::None))
            || p.types.get(self.subject as usize) != Some(&Type::Bool)
        {
            return None;
        }
        let [t, left, f, right] = self.arms;
        let raw = |id: ExprId, ty: Type| {
            p.types.get(id as usize) == Some(&ty)
                && matches!(p.resolutions.get(id as usize), Some(Res::None))
        };
        if !raw(t, Type::Bool)
            || !raw(f, Type::Bool)
            || !raw(left, Type::Task)
            || !raw(right, Type::Task)
        {
            return None;
        }
        let plan = MatchPlan::checked(e, &p.resolutions)?;
        let Res::Compute { op } = p.resolutions.get(self.subject as usize)? else {
            return None;
        };
        match self.decision {
            Decision::Even {
                remainder,
                cursor,
                divisor,
                zero,
            } => {
                let Inputs::Binary(BinOp::Eq, modulo, _) = op.bind(plan.subject).ok()? else {
                    return None;
                };
                let Res::Compute { op } = p.resolutions.get(remainder as usize)? else {
                    return None;
                };
                if op.integer != Some(Integer::Signed(IntTy::I32))
                    || !matches!(op.bind(modulo), Ok(Inputs::Binary(BinOp::Mod, _, _)))
                    || p.types.get(remainder as usize) != Some(&INDEX)
                    || ![cursor, divisor, zero].into_iter().all(|id| raw(id, INDEX))
                {
                    return None;
                }
            }
            Decision::Tail {
                not,
                less,
                cursor,
                two,
                at_most,
                again,
                three,
            } => {
                let Inputs::StopOn(false, negated, tail) = op.bind(plan.subject).ok()? else {
                    return None;
                };
                let Res::Compute { op } = p.resolutions.get(not as usize)? else {
                    return None;
                };
                let Inputs::Unary(UnOp::Not, test) = op.bind(negated).ok()? else {
                    return None;
                };
                for (cmp, expr, expected) in [(less, test, BinOp::Lt), (at_most, tail, BinOp::Le)] {
                    let Res::Compute { op } = p.resolutions.get(cmp as usize)? else {
                        return None;
                    };
                    if !matches!(op.bind(expr),Ok(Inputs::Binary(bin,_,_)) if bin==expected) {
                        return None;
                    }
                }
                if ![not, less, at_most]
                    .into_iter()
                    .all(|id| p.types.get(id as usize) == Some(&Type::Bool))
                    || ![cursor, two, again, three]
                        .into_iter()
                        .all(|id| raw(id, INDEX))
                {
                    return None;
                }
            }
        }
        // Reuse the old checked non-trapping predicate evaluator for all
        // four induction values. Shape alone must not supply a schedule.
        let selected = ContinuationPlan::loop_selection(p, worker, e, index, &INDEX, 4).ok()?;
        (selected == (1, Some(self.alternate()))).then_some(())
    }

    pub(super) fn inspect(
        self,
        p: &CheckedProject,
        worker: &FnDef,
        plan: &ContinuationPlan,
        body: &Body,
        stages: &mut [Trace; 3],
    ) -> Option<(ExprId, ExprId, Effects)> {
        let [first, step, last] = &plan.sites[..] else {
            return None;
        };
        let [enter, each, finish] = stages;
        let (start, [verify, initial, print]) = projection(p, worker, plan, first, body, enter)?
        else {
            return None;
        };
        let (ready, [score, assign, output, mark]) = projection(p, worker, plan, step, body, each)?
        else {
            return None;
        };
        let (done, [must, end]) = projection(p, worker, plan, last, body, finish)? else {
            return None;
        };
        let (sum, seed) = binding(initial)?;
        let (value, call) = binding(score)?;
        let index = &plan.spills[0].binding;
        let control = plan.counted_loop.as_ref()?;
        if control.trips != 4
            || control.break_at.is_some()
            || step.alternate_task != Some(self.alternate())
            || start != plan.spills[1].binding
            || sum != plan.spills[2].binding
            || !matches!(seed.kind, ExprKind::Int(0))
            || !matches!(p.resolutions.get(seed.id as usize), Some(Res::None))
            || settle_literal(p.types.get(seed.id as usize)?.clone()) != INDEX
        {
            return None;
        }
        let mut check = None;
        enter.check_flag(p, eval(verify)?, start, &mut check)?;
        enter.ids.push(seed.id);
        enter.print(p, eval(print)?)?;

        let (_, wait) = binding(step.instructions(body)?.first()?)?;
        let ExprKind::Await(operand) = &wait.kind else {
            return None;
        };
        self.checked(p, worker, index, operand)?;
        let cursor = self.trace(&mut each.ids);
        let magnitude = each.parity_score(p, call, ready, index)?;
        let Statement::Assign(store) = &assign.op else {
            return None;
        };
        let StoreValue::Compound {
            read,
            operator: BinOp::Add,
            rhs,
        } = store.value_plan()
        else {
            return None;
        };
        // score is int (I64), but the inferred scalar is I32. Only this
        // ordinary checked addition is allowed to normalize into its width.
        if store.ty != INDEX
            || read.id != store.target.id
            || store.update != Update::Compound(BinOp::Add)
            || !matches!(store.destination(),Place::Local(name) if name==sum)
        {
            return None;
        }
        each.local(p, read, &INDEX, sum)?;
        each.local(p, rhs, &INT, value)?;
        each.print_number(p, eval(output)?, &INT, value)?;
        each.parity_mark(p, eval(mark)?, index, i64::from(self.scheduled()))?;
        let expected = if self.scheduled() { 4 } else { 2 };
        if finish.check_signed_sum(p, eval(must)?, done, sum, &mut check)? != expected {
            return None;
        }
        finish.print(p, eval(end)?)?;
        let write = accumulator::Write {
            declaration: seed.id,
            target: store.target.id,
            update: store.update,
            rhs: rhs.id,
        };
        Some((
            seed.id,
            cursor,
            Effects::Parity(Parity {
                selector: self,
                write,
                magnitude,
            }),
        ))
    }
}
