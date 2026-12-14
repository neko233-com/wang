//! A single captured timer has the same frame layout as a nested leaf.
//! Prove what it observes separately from where the operand came from.
use super::*;
use crate::ir::typed_scope::local_name;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ir) struct TimerStep {
    pub(in crate::ir) expected: TaskOutcomeCase,
    effects: Trace,
    messages: Vec<(ExprId, String)>,
}

impl TimerStep {
    pub(in crate::ir) fn helpers_proved(&self, p: &CheckedProject) -> bool {
        self.effects.helpers_proved(p)
    }

    pub(in crate::ir) fn prove(p: &CheckedProject, worker: &FnDef) -> Option<Self> {
        let [(timer, Type::Task)] = &worker.params[..] else {
            return None;
        };
        let plan = p.continuation(&worker.key)?;
        let source = worker.body.as_ref()?;
        let [site] = &plan.sites[..] else {
            return None;
        };
        if !worker.is_async
            || worker.ret != Type::Void
            || worker.is_pub
            || worker.is_extern
            || worker.module != p.entry
            || worker.key != format!("m{}::{}", p.entry, worker.name)
            || worker.generic_instance.is_some()
            || !worker.type_params.is_empty()
            || !worker.annotations.is_empty()
            || !worker.take_params.is_empty()
            || !worker.mutable_params.is_empty()
            || !straight(&mut BTreeSet::from([timer.as_str()]), &source.stmts)
            || plan.slots != [ResumeSlot::Task]
            || !plan.spills.is_empty()
            || plan.deadline_start.is_some()
            || plan.child_start.is_some()
            || plan.counted_loop.is_some()
            || site.task_slot != 0
            || site.pc != ResumePc::FIRST
            || site.edge != ResumeEdge::Stop
            || site.range != (0..source.stmts.len())
        {
            return None;
        }
        let unit = plan.unit_await.as_ref()?;
        let inspect = |body: &Body| -> Option<Self> {
            let step = site.instructions(body)?;
            if !unit.matches_step(p, worker, step)
                || unit.binding != *timer
                || step.len() != body.instructions.len()
            {
                return None;
            }
            let [_, project, check, metadata @ .., message] = step else {
                return None;
            };
            let (flag, matched) = binding(project)?;
            let projection = UnitAwait::terminal_match(p, worker.module, matched)?;
            if p.types.get(matched.id as usize) != Some(&Type::Bool)
                || !matches!(p.resolutions.get(unit.subject_id as usize), Some(Res::None))
            {
                return None;
            }
            let mut effects = Trace::default();
            effects
                .ids
                .extend([unit.await_id, unit.operand, unit.match_id, unit.subject_id]);
            let mut truth = [false; 3];
            for arm in projection.arms() {
                let PatternPlan::PayloadCase(case, None) = arm.pattern else {
                    return None;
                };
                let ExprKind::Bool(value) = arm.result.kind else {
                    return None;
                };
                if p.types.get(arm.result.id as usize) != Some(&Type::Bool)
                    || !matches!(p.resolutions.get(arm.result.id as usize), Some(Res::None))
                {
                    return None;
                }
                *truth.get_mut(case.ordinal() as usize)? = value;
                effects.ids.push(arm.result.id);
            }
            // Only one terminal cause can satisfy the exact assertion.
            // For the two negative assertions all other arms yield true.
            let expected = match truth {
                [true, false, false] => TaskOutcomeCase::Ready,
                [true, false, true] => TaskOutcomeCase::Cancelled,
                [true, true, false] => TaskOutcomeCase::Failed,
                _ => return None,
            };
            let mut helper = None;
            let predicate = effects.check(p, eval(check)?, &mut helper)?;
            let observation = if expected == TaskOutcomeCase::Ready {
                predicate
            } else {
                effects.ids.push(predicate.id);
                let Res::Compute { op } = p.resolutions.get(predicate.id as usize)? else {
                    return None;
                };
                let Inputs::Unary(UnOp::Not, read) = op.bind(predicate).ok()? else {
                    return None;
                };
                if !matches!(predicate.kind, ExprKind::Unary { op: UnOp::Not, .. }) {
                    return None;
                }
                read
            };
            effects.local(p, observation, &Type::Bool, flag)?;
            match (expected, metadata) {
                (TaskOutcomeCase::Failed, [code]) => {
                    let query = effects.check(p, eval(code)?, &mut helper)?;
                    effects.ids.extend(Self::range_rejection(p, query, timer)?);
                }
                (TaskOutcomeCase::Ready | TaskOutcomeCase::Cancelled, []) => {}
                _ => return None,
            }
            effects.print(p, eval(message)?)?;
            let messages = graph::checked_messages(p, body, [&effects])?;
            Some(Self {
                expected,
                effects,
                messages,
            })
        };
        let result = inspect(executable_body(p, worker).ok()??)?;
        (inspect(&Body::lower(p, source).ok()?)? == result).then_some(result)
    }

    /// Cancellation and an arbitrary failed Task are not range rejection.
    /// Authenticate the nested call, same timer receiver and equality.
    pub(in crate::ir) fn range_rejection(
        p: &CheckedProject,
        e: &Expr,
        timer: &str,
    ) -> Option<[ExprId; 4]> {
        let Res::Compute { op } = p.resolutions.get(e.id as usize)? else {
            return None;
        };
        let Inputs::Binary(BinOp::Eq, code, expected) = op.bind(e).ok()? else {
            return None;
        };
        let call = Call::lower(code, p.resolutions.get(code.id as usize)?)?;
        let [owner] = call.arguments() else {
            return None;
        };
        let ExprKind::Call { callee, .. } = &code.kind else {
            return None;
        };
        let ExprKind::Field { base, name } = &callee.kind else {
            return None;
        };
        if !matches!(e.kind, ExprKind::Binary { op: BinOp::Eq, .. })
            || !matches!(call.target, CallTarget::Builtin("Task.DeadlineFailureCode"))
            || name != "DeadlineFailureCode"
            || !matches!(&base.kind,ExprKind::Ident(n) if n=="Task")
            || local_name(p, owner, &Type::Task)? != timer
            || !matches!(expected.kind,ExprKind::Int(n) if n==crate::ir::DeadlineFailure::OutOfRange as i64)
            || !matches!(p.resolutions.get(expected.id as usize), Some(Res::None))
            || p.types.get(e.id as usize) != Some(&Type::Bool)
            || [code, expected]
                .iter()
                .any(|arg| p.types.get(arg.id as usize) != Some(&Type::Int(IntTy::I32)))
        {
            return None;
        }
        Some([e.id, code.id, owner.id, expected.id])
    }
}
