//! Compiler-side ownership facts for a bounded ordinary `Task.Launch`.
//! This plan does not transfer ownership to the runtime or prove error cleanup.

use wang_core::ast::{Expr, ExprKind};
use wang_core::checker::{CheckedProject, FnDef, Res};
use wang_core::types::{IntTy, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CaptureOwner {
    Scalar,
    RetainArc,
    MoveArcResult,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct OrdinaryCapturePlan {
    slots: [CaptureOwner; 4],
    len: usize,
}

impl OrdinaryCapturePlan {
    pub(super) fn checked(
        project: &CheckedProject,
        target: &Expr,
        worker: &FnDef,
        args: &[Expr],
    ) -> Option<Self> {
        let Res::FnRef { module, name } = project.resolutions.get(target.id as usize)? else {
            return None;
        };
        if *module != worker.module || *name != worker.name || !ordinary_wang(worker)
            || worker.ret != Type::Void || args.len() != worker.params.len() || args.len() > 4
        {
            return None;
        }
        let mut slots = [CaptureOwner::Scalar; 4];
        for ((slot, arg), (_, formal)) in slots.iter_mut().zip(args).zip(&worker.params) {
            if project.types.get(arg.id as usize)? != formal {
                return None;
            }
            *slot = match formal {
                Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) => CaptureOwner::Scalar,
                Type::Arc(inner) if **inner == Type::Int(IntTy::I64) => match
                    (&arg.kind, project.resolutions.get(arg.id as usize)?)
                {
                    // Checked locals use Res::None; a global is not a local borrow.
                    (ExprKind::Ident(_), Res::None) => CaptureOwner::RetainArc,
                    (ExprKind::Call { .. }, Res::Builtin { name }) if name == "Arc.New" => {
                        CaptureOwner::MoveArcResult
                    }
                    (ExprKind::Call { .. }, Res::Fn { module, name, is_extern: false, .. }) => {
                        let producer = project.functions.get(&format!("m{module}::{name}"))?;
                        if !ordinary_wang(producer) || &producer.ret != formal {
                            return None;
                        }
                        CaptureOwner::MoveArcResult
                    }
                    _ => return None,
                },
                _ => return None,
            };
        }
        Some(Self { slots, len: args.len() })
    }

    pub(super) fn slots(&self) -> &[CaptureOwner] {
        &self.slots[..self.len]
    }
}

fn ordinary_wang(function: &FnDef) -> bool {
    !function.is_extern
        && !function.is_async
        && function.body.is_some()
        && function.take_params.is_empty()
        && function.mutable_params.is_empty()
        && function.type_params.is_empty()
        && !function.is_specialization_template()
        && function.generic_instance.is_none()
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod tests {
    use super::*;
    use wang_core::driver::build_sources;
    use wang_core::ir::{executable_body, Call, CallTarget, Statement};

    #[test]
    fn ordinary_plan_classifies_exact_operands_without_claiming_legacy_channel_or_clone() {
        use CaptureOwner::*;
        let source = r#"
            fn worker(left: int64, owner: Arc<int64>, right: bool) {}
            fn channels(owner: Arc<int64>, ch: Channel<int64>) {}
            fn scalars(flag: bool, signed: int64, unsigned: uint64, real: float64) {}
            fn empty() {}
            fn fresh() -> Arc<int64> { return Arc.New(13); }

            fn main() {
                let owner: Arc<int64> = Arc.New(7);
                let left: int64 = -1;
                let unsigned: uint64 = 2;
                let real: float64 = 1.25;
                let channel: Channel<int64> = Channel.Create(1);
                let borrowed = Task.Launch(worker, left, owner, true);
                let produced = Task.Launch(worker, left, fresh(), false);
                let constructed = Task.Launch(worker, left, Arc.New(8 as int64), true);
                let plain = Task.Launch(scalars, false, left, unsigned, real);
                let zero = Task.Launch(empty);
                let with_channel = Task.Launch(channels, owner, channel);
                let with_clone = Task.Launch(worker, left, owner.Clone(), true);
                borrowed.Join();
                produced.Join();
                constructed.Join();
                plain.Join();
                zero.Join();
                with_channel.Join();
                with_clone.Join();
            }
        "#;
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let main = &project.functions[&format!("m{}::main", project.entry)];
        let body = executable_body(&project, main).unwrap().unwrap();
        let plan_for = |label| {
            let expr = body.instructions.iter().find_map(|instruction| match &instruction.op {
                Statement::Bind { name, init } if name == label => Some(init),
                _ => None,
            }).unwrap();
            let call = Call::lower(expr, &project.resolutions[expr.id as usize]).unwrap();
            assert!(matches!(call.target, CallTarget::Builtin("Task.Launch")));
            let (target, args) = call.arguments().split_first().unwrap();
            let Res::FnRef { module, name } = &project.resolutions[target.id as usize] else {
                panic!("expected a named worker");
            };
            let worker = &project.functions[&format!("m{module}::{name}")];
            OrdinaryCapturePlan::checked(&project, target, worker, args)
                .map(|plan| plan.slots().to_vec())
        };

        assert_eq!(plan_for("borrowed"), Some(vec![Scalar, RetainArc, Scalar]));
        assert_eq!(plan_for("produced"), Some(vec![Scalar, MoveArcResult, Scalar]));
        assert_eq!(plan_for("constructed"), Some(vec![Scalar, MoveArcResult, Scalar]));
        assert_eq!(plan_for("plain"), Some(vec![Scalar; 4]));
        assert_eq!(plan_for("zero"), Some(Vec::new()));
        assert_eq!(plan_for("with_channel"), None);
        assert_eq!(plan_for("with_clone"), None);
    }
}
