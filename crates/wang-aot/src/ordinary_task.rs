//! One ordered input for the existing task emitter. Only the Win64 named
//! Task.Launch subset has exact capture facts. These facts do not transfer
//! ownership to the runtime or authorize new frees on any exit edge.

use super::TaskLaunch;
use wang_core::ast::{Expr, ExprId, ExprKind, Stmt};
use wang_core::checker::{CheckedProject, FnDef, Res};
use wang_core::ir::{executable_body, Call, CallTarget, Statement};
use wang_core::types::{IntTy, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CaptureOwner {
    Scalar,
    RetainArc,
    MoveArcResult,
}

const MAX_ARGS: usize = 4;

/// The original argument expressions (including their IDs), formals and
/// launch mode stay paired until emission. No extra heap copy of the types.
pub(super) struct InvocationPlan<'a> {
    pub(super) launch: TaskLaunch<'a>,
    worker: &'a FnDef,
    args: &'a [Expr],
    // All slots or none. None preserves existing marshalling, even for an Arc
    // next to an unclassified argument; it never means "all scalar".
    owners: Option<[CaptureOwner; MAX_ARGS]>,
}

impl<'a> InvocationPlan<'a> {
    pub(super) fn checked(
        project: &'a CheckedProject,
        key: &str,
        args: &'a [Expr],
        launch: TaskLaunch<'a>,
        win64_msvc: bool,
    ) -> Result<Self, String> {
        if args.len() > MAX_ARGS {
            return Err("AOT task launch supports at most 4 arguments".into());
        }
        let worker = project.functions.get(key).ok_or("unknown task function")?;
        if worker.params.len() != args.len() {
            return Err("AOT task parameter mismatch".into());
        }
        let owners = match &launch {
            TaskLaunch::Ordinary(Some(target)) if win64_msvc => {
                ordinary_owners(project, target, key, worker, args)?
            }
            _ => None,
        };
        Ok(Self { launch, worker, args, owners })
    }

    pub(super) fn has_exact_ordinary_captures(&self) -> bool {
        self.owners.is_some()
    }

    pub(super) fn slots(&self) -> impl Iterator<Item = (&'a Expr, &'a Type, Option<CaptureOwner>)> + '_ {
        self.args.iter().zip(&self.worker.params).enumerate().map(move |(i, (arg, (_, ty)))| {
            (arg, ty, self.owners.as_ref().map(|owners| owners[i]))
        })
    }
}

/// Ok(None) is a supported lowering outside this proof. Contradictory checked
/// metadata must not quietly select the unclassified path.
fn ordinary_owners(
    project: &CheckedProject,
    target: &Expr,
    key: &str,
    worker: &FnDef,
    args: &[Expr],
) -> Result<Option<[CaptureOwner; MAX_ARGS]>, String> {
    let (module, name) = match project.resolutions.get(target.id as usize) {
        Some(Res::FnRef { module, name }) => (*module, name),
        // fn_key_of also accepts a resolved call, not a named reference.
        Some(Res::Fn { .. }) => return Ok(None),
        _ => return Err("AOT missing checked task target resolution".into()),
    };
    if worker.key != key || module != worker.module || *name != worker.name {
        return Err("AOT checked task target mismatch".into());
    }
    if !ordinary_wang(worker) || worker.ret != Type::Void {
        return Ok(None);
    }
    let Some(Type::Fn(params, ret)) = project.types.get(target.id as usize) else {
        return Err("AOT missing checked task target signature".into());
    };
    if **ret != worker.ret || params.iter().ne(worker.params.iter().map(|(_, ty)| ty)) {
        return Err("AOT checked task target signature mismatch".into());
    }

    let mut owners = [CaptureOwner::Scalar; MAX_ARGS];
    let mut exact = true;
    for ((slot, arg), (_, formal)) in owners.iter_mut().zip(args).zip(&worker.params) {
        let actual = project.types.get(arg.id as usize)
            .ok_or_else(|| format!("AOT missing type for expression {}", arg.id))?;
        let resolution = project.resolutions.get(arg.id as usize)
            .ok_or_else(|| format!("AOT missing task operand resolution for expression {}", arg.id))?;
        // Task.Launch checks operands without a formal coercion target. A
        // narrower integer or literal is not a corrupt worker signature.
        if actual != formal {
            exact = false;
            continue;
        }
        match formal {
            Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) => {}
            Type::Arc(inner) if **inner == Type::Int(IntTy::I64) => match (&arg.kind, resolution) {
                (ExprKind::Ident(_), Res::None) => *slot = CaptureOwner::RetainArc,
                (ExprKind::Call { .. }, Res::Builtin { name }) if name == "Arc.New" => {
                    *slot = CaptureOwner::MoveArcResult;
                }
                (ExprKind::Call { .. }, Res::Fn { module, name, is_extern: false, .. }) => {
                    let producer_key = format!("m{module}::{name}");
                    let producer = project.functions.get(&producer_key)
                        .ok_or("AOT missing checked task capture producer")?;
                    if producer.key != producer_key || producer.module != *module || producer.name != *name {
                        return Err("AOT checked task capture producer mismatch".into());
                    }
                    if !ordinary_wang(producer) {
                        exact = false;
                    } else if &producer.ret != actual {
                        return Err("AOT checked task capture result mismatch".into());
                    } else {
                        *slot = CaptureOwner::MoveArcResult;
                    }
                }
                _ => exact = false,
            },
            _ => exact = false,
        }
    }
    Ok(exact.then_some(owners))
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


// This is a private design input, not a runtime mode. The existing emitter
// still consumes only InvocationPlan and cannot acquire disposal authority.
#[allow(dead_code)]
pub(super) struct StagedInvocation<'a> {
    pub(super) worker: &'a FnDef,
    args: &'a [Expr],
    actions: [StageAction; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StageAction {
    CopyI64,
    RetainArcI64,
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub(super) struct StageSlot<'a> {
    pub(super) argument: &'a Expr,
    pub(super) context_offset: usize,
    pub(super) action: StageAction,
}

#[allow(dead_code)]
impl<'a> StagedInvocation<'a> {
    // Native context words are [count, operand 0, operand 1, unused, unused].
    pub(super) const CONTEXT_WORDS: usize = 1 + MAX_ARGS;
    const WORD_BYTES: usize = std::mem::size_of::<i64>();

    /// The first private tier is a bound call in the executable outer entry
    /// block. This proves staging shape only; it does not authorize admission,
    /// choose a runtime asset, or dispose anything.
    pub(super) fn for_entry_site(
        project: &'a CheckedProject,
        site: ExprId,
        win64_msvc: bool,
    ) -> Result<Option<Self>, String> {
        if !win64_msvc || !project.globals.is_empty() || project.checked_task_leaf(site).is_some() {
            return Ok(None);
        }
        let Some(entry) = project.functions.get(&format!("m{}::main", project.entry)) else {
            return Ok(None);
        };
        if !ordinary_wang(entry) {
            return Ok(None);
        }
        let Some(source) = entry.body.as_ref() else {
            return Ok(None);
        };
        let Some(body) = executable_body(project, entry).map_err(|error| error.to_string())? else {
            return Ok(None);
        };
        let prefix = body.executable_prefix();
        let Some(call_index) = prefix.iter().position(|instruction| {
            matches!(&instruction.op, Statement::Bind { init, .. } if init.id == site)
        }) else {
            return Ok(None);
        };
        let Statement::Bind { name, init } = &prefix[call_index].op else {
            return Ok(None);
        };
        let Some(source_index) = source.stmts.iter().position(|statement| {
            matches!(statement, Stmt::Let { name: n, init: value, .. } if n == name && value.id == site)
        }) else {
            return Ok(None);
        };
        let Some(call) = project.resolutions.get(site as usize).and_then(|res| Call::lower(init, res))
        else {
            return Ok(None);
        };
        if !matches!(call.target, CallTarget::Builtin("Task.Launch")) {
            return Ok(None);
        }
        let Some((target, args)) = call.arguments().split_first() else {
            return Ok(None);
        };
        if !(1..=2).contains(&args.len()) || !matches!(&target.kind, ExprKind::Ident(_)) {
            return Ok(None);
        }
        let Some(Res::FnRef { module, name }) = project.resolutions.get(target.id as usize) else {
            return Ok(None);
        };
        let key = format!("m{module}::{name}");
        let plan = InvocationPlan::checked(project, &key, args, TaskLaunch::Ordinary(Some(target)), true)?;
        let mut actions = [StageAction::CopyI64; 2];
        let (mut scalar, mut arc) = (false, false);
        for (action, (arg, ty, owner)) in actions.iter_mut().zip(plan.slots()) {
            if !matches!(project.resolutions.get(arg.id as usize), Some(Res::None)) {
                return Ok(None);
            }
            let immutable_local = || {
                let ExprKind::Ident(local) = &arg.kind else {
                    return false;
                };
                // Do not skip a nearer mutable or otherwise unsupported binding.
                let Some(Stmt::Let { mutable: false, init, .. }) = source.stmts[..source_index]
                    .iter().rev().find(|stmt| matches!(stmt, Stmt::Let { name, .. } if name == local))
                else {
                    return false;
                };
                project.types.get(init.id as usize) == Some(ty)
                    && prefix[..call_index].iter().any(|instruction| {
                        matches!(&instruction.op, Statement::Bind { name, init: lowered }
                            if name == local && lowered.id == init.id)
                    })
            };
            match (owner, ty) {
                (Some(CaptureOwner::Scalar), Type::Int(IntTy::I64))
                    if !scalar && (matches!(&arg.kind, ExprKind::Int(_)) || immutable_local()) =>
                {
                    scalar = true;
                }
                (Some(CaptureOwner::RetainArc), Type::Arc(inner))
                    if !arc && **inner == Type::Int(IntTy::I64) && immutable_local() =>
                {
                    *action = StageAction::RetainArcI64;
                    arc = true;
                }
                _ => return Ok(None),
            }
        }
        Ok(Some(Self { worker: plan.worker, args, actions }))
    }

    pub(super) fn slots(&self) -> impl Iterator<Item = StageSlot<'a>> + '_ {
        self.args.iter().enumerate().map(|(index, argument)| self.slot(index, argument))
    }

    /// Only the initialized prefix belongs to the caller before handoff.
    /// At full initialization this is also the same typed release inventory
    /// for the future consuming callback. The allocation is not a slot.
    pub(super) fn rollback(
        &self,
        initialized: usize,
    ) -> Option<impl Iterator<Item = StageSlot<'a>> + '_> {
        let prefix = self.args.get(..initialized)?;
        Some(prefix.iter().enumerate().rev().filter_map(|(index, argument)| {
            (self.actions[index] == StageAction::RetainArcI64).then(|| self.slot(index, argument))
        }))
    }

    fn slot(&self, index: usize, argument: &'a Expr) -> StageSlot<'a> {
        StageSlot { argument, context_offset: (index + 1) * Self::WORD_BYTES, action: self.actions[index] }
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod caller_rollback_tests;

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod tests {
    use super::*;
    use wang_core::driver::build_sources;
    use wang_core::ir::{executable_body, Call, CallTarget, Statement};

    fn launch<'a>(project: &'a CheckedProject, label: &str) -> (&'a Expr, &'a [Expr], String) {
        let main = &project.functions[&format!("m{}::main", project.entry)];
        let body = executable_body(project, main).unwrap().unwrap();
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
        (target, args, format!("m{module}::{name}"))
    }


    fn entry_bind_site(project: &CheckedProject, label: &str) -> ExprId {
        let entry = &project.functions[&format!("m{}::main", project.entry)];
        executable_body(project, entry).unwrap().unwrap().executable_prefix().iter()
            .find_map(|instruction| match &instruction.op {
                Statement::Bind { name, init } if name == label => Some(init.id),
                _ => None,
            }).expect("checked outer entry binding")
    }

    #[test]
    fn staged_ordinary_invocation_binds_slot_order_and_initialized_rollback() {
        use StageAction::*;
        let source = r#"
            fn scalar(n: int64) {}
            fn left(owner: Arc<int64>, n: int64) {}
            fn right(n: int64, owner: Arc<int64>) {}
            fn main() {
                let owner: Arc<int64> = Arc.New(5000000001);
                let n: int64 = 5000000002;
                let scalar_only = Task.Launch(scalar, n);
                let retain_first = Task.Launch(left, owner, n);
                let retain_last = Task.Launch(right, n, owner);
                scalar_only.Join();
                retain_first.Join();
                retain_last.Join();
            }
        "#;
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        assert_eq!(StagedInvocation::CONTEXT_WORDS, 5);
        for (label, actions) in [
            ("scalar_only", &[CopyI64][..]),
            ("retain_first", &[RetainArcI64, CopyI64][..]),
            ("retain_last", &[CopyI64, RetainArcI64][..]),
        ] {
            let site = entry_bind_site(&project, label);
            let plan = StagedInvocation::for_entry_site(&project, site, true).unwrap().unwrap();
            let (_, args, key) = launch(&project, label);
            assert_eq!(plan.worker.key, key);
            let slots: Vec<_> = plan.slots().collect();
            assert_eq!(slots.len(), actions.len());
            for (index, (slot, action)) in slots.iter().zip(actions).enumerate() {
                assert_eq!(slot.argument.id, args[index].id);
                assert_eq!(slot.context_offset, (index + 1) * 8);
                assert_eq!(slot.action, *action);
            }
            for initialized in 0..=actions.len() {
                let rollback: Vec<_> = plan.rollback(initialized).unwrap()
                    .map(|slot| (slot.argument.id, slot.context_offset, slot.action)).collect();
                let gold: Vec<_> = actions[..initialized].iter().enumerate().rev()
                    .filter(|(_, action)| **action == RetainArcI64)
                    .map(|(index, action)| (args[index].id, (index + 1) * 8, *action)).collect();
                assert_eq!(rollback, gold);
            }
            assert!(plan.rollback(actions.len() + 1).is_none());
        }
    }

    #[test]
    fn staged_ordinary_invocation_has_no_authority_for_legacy_shapes() {
        let source = r#"
            fn scalar(n: int64) {}
            fn arc(owner: Arc<int64>) {}
            fn both(left: int64, right: int64) {}
            fn pair(left: Arc<int64>, right: Arc<int64>) {}
            fn fresh() -> Arc<int64> { return Arc.New(5000000001); }
            fn effect() -> int64 { return 5000000002; }
            fn main() {
                let n: int64 = 5000000003;
                let owner: Arc<int64> = Arc.New(5000000004);
                var changing: Arc<int64> = Arc.New(5000000005);
                let good = Task.Launch(arc, owner);
                let scoped = Task.LaunchScoped(arc, owner);
                let mutable = Task.Launch(arc, changing);
                let produced = Task.Launch(arc, fresh());
                let call_scalar = Task.Launch(scalar, effect());
                let same = Task.Launch(pair, owner, owner);
                let wide = Task.Launch(both, n, n);
                good.Join();
                scoped.Join();
                mutable.Join();
                produced.Join();
                call_scalar.Join();
                same.Join();
                wide.Join();
            }
        "#;
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        for label in ["mutable", "produced", "call_scalar", "same", "wide"] {
            let (target, args, key) = launch(&project, label);
            // Still recognized under preexisting marshalling, not as an owned transfer.
            assert!(InvocationPlan::checked(&project, &key, args, TaskLaunch::Ordinary(Some(target)), true)
                .unwrap().owners.is_some());
        }
        for label in ["scoped", "mutable", "produced", "call_scalar", "same", "wide"] {
            let site = entry_bind_site(&project, label);
            assert!(StagedInvocation::for_entry_site(&project, site, true).unwrap().is_none(), "{label}");
        }
        let good = entry_bind_site(&project, "good");
        assert!(StagedInvocation::for_entry_site(&project, good, true).unwrap().is_some());
        assert!(StagedInvocation::for_entry_site(&project, good, false).unwrap().is_none());
        assert!(StagedInvocation::for_entry_site(&project, u32::MAX, true).unwrap().is_none());
    }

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
        let plan_for = |label| {
            let (target, args, key) = launch(&project, label);
            let plan = InvocationPlan::checked(
                &project, &key, args, TaskLaunch::Ordinary(Some(target)), true,
            ).unwrap();
            plan.owners.map(|_| plan.slots().map(|(_, _, owner)| owner.unwrap()).collect::<Vec<_>>())
        };

        assert_eq!(plan_for("borrowed"), Some(vec![Scalar, RetainArc, Scalar]));
        assert_eq!(plan_for("produced"), Some(vec![Scalar, MoveArcResult, Scalar]));
        assert_eq!(plan_for("constructed"), Some(vec![Scalar, MoveArcResult, Scalar]));
        assert_eq!(plan_for("plain"), Some(vec![Scalar; 4]));
        assert_eq!(plan_for("zero"), Some(Vec::new()));
        assert_eq!(plan_for("with_channel"), None);
        assert_eq!(plan_for("with_clone"), None);
    }

    #[test]
    fn ordinary_plan_preserves_operand_identity_and_all_or_none_coverage() {
        let source = r#"
            fn pair(left: Arc<int64>, right: Arc<int64>) {}
            fn wide(value: int64, owner: Arc<int64>) {}
            fn main() {
                let saved: Arc<int64> = Arc.New(19);
                let small: int32 = -7;
                let same = Task.Launch(pair, saved, saved);
                let mixed = Task.Launch(wide, small, saved);
                same.Join();
                mixed.Join();
            }
        "#;
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (target, args, key) = launch(&project, "same");
        let ordinary = || TaskLaunch::Ordinary(Some(target));
        let plan = InvocationPlan::checked(&project, &key, args, ordinary(), true).unwrap();
        let slots: Vec<_> = plan.slots().collect();
        assert_eq!(slots.len(), 2);
        assert_ne!(args[0].id, args[1].id);
        for (i, (arg, ty, owner)) in slots.into_iter().enumerate() {
            assert_eq!(arg.id, args[i].id);
            assert_eq!(ty, &project.types[arg.id as usize]);
            assert_eq!(owner, Some(CaptureOwner::RetainArc));
        }
        for other in [TaskLaunch::Ordinary(None), TaskLaunch::Scoped, TaskLaunch::Fallible,
                      TaskLaunch::Detached, TaskLaunch::CheckedLeaf] {
            assert!(InvocationPlan::checked(&project, &key, args, other, true).unwrap().owners.is_none());
        }
        assert!(InvocationPlan::checked(&project, &key, args, ordinary(), false).unwrap().owners.is_none());

        let (target, args, key) = launch(&project, "mixed");
        let plan = InvocationPlan::checked(
            &project, &key, args, TaskLaunch::Ordinary(Some(target)), true,
        ).unwrap();
        assert_eq!(project.types[args[0].id as usize], Type::Int(IntTy::I32));
        assert_eq!(plan.worker.params[0].1, Type::Int(IntTy::I64));
        assert!(plan.owners.is_none());
        assert!(plan.slots().all(|(_, _, owner)| owner.is_none()));
    }

    #[test]
    fn ordinary_plan_rejects_inconsistent_target_signature_and_operand_metadata() {
        let source = r#"
            fn worker(n: int64) {}
            fn other(n: int64) {}
            fn main() {
                let n: int64 = 3;
                let job = Task.Launch(worker, n);
                job.Join();
            }
        "#;
        let mut project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (target, args, key) = launch(&project, "job");
        let ordinary = || TaskLaunch::Ordinary(Some(target));
        let other = format!("m{}::other", project.entry);
        assert_eq!(InvocationPlan::checked(&project, &other, args, ordinary(), true).err().as_deref(),
            Some("AOT checked task target mismatch"));
        assert_eq!(InvocationPlan::checked(&project, &key, &[], ordinary(), true).err().as_deref(),
            Some("AOT task parameter mismatch"));
        let too_many = vec![args[0].clone(); 5];
        assert_eq!(InvocationPlan::checked(&project, &key, &too_many, ordinary(), true).err().as_deref(),
            Some("AOT task launch supports at most 4 arguments"));
        let mut missing = args.to_vec();
        missing[0].id = u32::MAX;
        assert!(InvocationPlan::checked(&project, &key, &missing, ordinary(), true)
            .err().is_some_and(|error| error.starts_with("AOT missing type for expression")));

        let id = target.id;
        std::sync::Arc::get_mut(&mut project).unwrap().types[id as usize] =
            Type::Fn(vec![Type::Bool], Box::new(Type::Void));
        let (target, args, key) = launch(&project, "job");
        assert_eq!(InvocationPlan::checked(&project, &key, args, TaskLaunch::Ordinary(Some(target)), true)
            .err().as_deref(), Some("AOT checked task target signature mismatch"));
    }
}
