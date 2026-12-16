//! Exact checked PCs for one stock non-adjacent scalar await. This frame
//! cannot retain Wang locals, a VM, a callable value or an unchecked stack.

use super::*;
use super::super::{PublicationEffect, TraceFrame};
use crate::ast::{BinOp, Expr, ExprId, ExprKind, Stmt};
use crate::builtins::typed_result::{CompletionSubscription, RootThread};
use crate::checker::Res;
use crate::ir::{executable_body, CheckedTypedHandoff, Code, Integer, Statement};
use crate::scheduler::OwnedScheduler;
use crate::types::{IntTy, Type};
use std::sync::Weak;

const I32: Type = Type::Int(IntTy::I32);
const ARITHMETIC: Integer = Integer::Signed(IntTy::I32);

#[cfg(test)]
thread_local! {
    static DETACHED_ROUTE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Shape {
    launch_pc: usize,
    save_pc: usize,
    await_pc: usize,
    resume_pc: usize,
    sites: [ExprId; 4],
    add_inputs: [ExprId; 2],
}

pub(super) struct Plan {
    original: Weak<CheckedProject>,
    shape: Shape,
}

struct Proof<'p> {
    handoff: CheckedTypedHandoff<'p>,
    shape: Shape,
    capture: i32,
    carry: i32,
    launch: &'p Expr,
    wait: &'p Expr,
    after: &'p Expr,
}

fn prove_body<'p>(project: &'p CheckedProject, entry: &'p FnDef) -> Option<Proof<'p>> {
    if entry.ret != I32 || !entry.params.is_empty() || !entry.annotations.is_empty()
        || !project.globals.is_empty()
    {
        return None;
    }
    let body = executable_body(project, entry).ok()??;
    let [launch, save, wait, resume] = body.executable_prefix() else { return None };
    if body.instructions.len() != 4 { return None; }
    let Statement::Bind { name: task, init: launch } = &launch.op else { return None };
    let Statement::Bind { name: carried, init: save } = &save.op else { return None };
    let Statement::Bind { name: result, init: wait } = &wait.op else { return None };
    let Statement::Return(Some(after)) = &resume.op else { return None };
    if task == carried || task == result || carried == result { return None; }
    let [_, Stmt::Let { mutable: false, name, init, .. }, _, _] =
        entry.body.as_ref()?.stmts.as_slice() else { return None };
    if name != carried || init.id != save.id { return None; }

    let handoff = CheckedTypedHandoff::checked(project, entry, launch, wait)?;
    if !handoff.matches_generation(project)
        || !crate::ir::typed_task_leaf(project, handoff.worker(), handoff.launch().result)
        || handoff.capture_layout().bytes != 4 || handoff.capture_layout().alignment != 4
        || handoff.result_layout().bytes != 4 || handoff.result_layout().alignment != 4
    {
        return None;
    }
    let literal = |expr: &Expr| {
        let ExprKind::Int(bits) = &expr.kind else { return None };
        (project.types.get(expr.id as usize) == Some(&I32)
            && matches!(project.resolutions.get(expr.id as usize), Some(Res::None)))
            .then(|| i32::try_from(*bits).ok()).flatten()
    };
    let capture = literal(handoff.capture())?;
    let carry = literal(save)?;
    let ExprKind::Binary { op: BinOp::Add, left, right } = &after.kind else { return None };
    let local = |expr: &Expr, expected: &str| {
        matches!(&expr.kind, ExprKind::Ident(name) if name == expected)
            && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
            && project.types.get(expr.id as usize) == Some(&I32)
    };
    if !local(left, carried) || !local(right, result)
        || project.types.get(after.id as usize) != Some(&I32)
        || !matches!(project.resolutions.get(after.id as usize), Some(Res::Compute { op })
            if op.code == Code::Binary(BinOp::Add) && op.integer == Some(ARITHMETIC))
    {
        return None;
    }
    let sites = [launch.id, save.id, wait.id, after.id];
    let add_inputs = [left.id, right.id];
    let ids = [sites[0], sites[1], sites[2], sites[3], add_inputs[0], add_inputs[1],
        handoff.capture().id, handoff.wait().task_use];
    if ids.iter().enumerate().any(|(index, id)| ids[..index].contains(id)) { return None; }
    let shape = Shape { launch_pc: 0, save_pc: 1, await_pc: 2, resume_pc: 3, sites, add_inputs };
    Some(Proof { handoff, shape, capture, carry, launch, wait, after })
}

impl Plan {
    pub(super) fn prove(project: &Arc<CheckedProject>) -> Option<Self> {
        let entry = project.functions.get(&project.main_key()?)?;
        let proof = prove_body(project, entry)?;
        Some(Self { original: Arc::downgrade(project), shape: proof.shape })
    }

    fn rebind<'p>(&self, project: &'p Arc<CheckedProject>, entry: &'p FnDef) -> Option<Proof<'p>> {
        if !Arc::ptr_eq(&self.original.upgrade()?, project) { return None; }
        let proof = prove_body(project, entry)?;
        (proof.shape == self.shape).then_some(proof)
    }
}

struct Frame {
    program: Arc<CheckedProject>,
    plan: Plan,
    // Exactly one explicit live-out value and the authenticated result slot.
    carry: i32,
    result: CompletionSubscription,
}

impl Frame {
    fn wait_resume(self, active: &Arc<CheckedProject>, entry: &FnDef) -> Result<i32, RuntimeError> {
        let Frame { program, plan, carry, result } = self;
        let state = || failure(entry, entry.span, "E_TYPED_TASK_STATE");
        if !Arc::ptr_eq(&program, active) {
            return Err(state());
        }
        let proof = plan.rebind(active, entry).ok_or_else(state)?;
        // Save only a checked scalar and the owned result while suspended.
        // This is the process root, never a scheduler worker or VM call frame.
        let observed = result.wait_on_root(ROOT_ERROR_GRACE)
            .map_err(|code| failure(entry, proof.wait.span, code))?;
        let proof = plan.rebind(active, entry).ok_or_else(state)?;
        if proof.carry != carry { return Err(state()); }
        ARITHMETIC.arithmetic(BinOp::Add, i64::from(carry), i64::from(observed))
            .ok().and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| failure(entry, proof.after.span, "E_TYPED_TASK_STATE"))
    }
}

fn failure(entry: &FnDef, span: crate::Span, code: &'static str) -> RuntimeError {
    let mut error = RuntimeError::new(entry.module, span, format!("typed task binding failed: {code}"))
        .with_code(code);
    error.trace.push(TraceFrame { function: entry.name.clone(), module: entry.module, span: crate::Span::default() });
    error
}

pub(super) fn run(
    root: Root<'_, &FnDef>, project: &Arc<CheckedProject>, plan: Plan,
    terminal: Option<Unretired<'_>>,
) -> Result<i32, FreshCliFailure> {
    let Root { mut vm, project: armed, state: entry, close, join_stats } = root;
    let diagnose = |error: RuntimeError| FreshCliFailure::Run(vec![error.diagnostic(project)]);
    if !std::ptr::eq(armed, project.as_ref())
        || !vm.project().is_some_and(|loaded| Arc::ptr_eq(loaded, project))
    {
        return Err(diagnose(failure(entry, entry.span, "E_TYPED_TASK_OWNER")));
    }
    let proof = plan.rebind(project, entry)
        .ok_or_else(|| diagnose(failure(entry, entry.span, "E_TYPED_TASK_STATE")))?;
    let physical_root = RootThread::capture()
        .ok_or_else(|| diagnose(failure(entry, proof.launch.span, "E_TYPED_TASK_OWNER")))?;
    vm.publication_phase = PublicationPhase::OneShotMain;
    vm.require_committed_effect(PublicationEffect::Worker, entry.module, proof.launch.span)
        .map_err(diagnose)?;
    let reservation = vm.ordinary_owner.as_ref()
        .filter(|owner| owner.is_fresh_global_free_entry())
        .and_then(|owner| owner.reserve())
        .ok_or_else(|| diagnose(failure(entry, proof.launch.span, "E_TYPED_TASK_ADMISSION")))?;
    let fs_grants = vm.fs_grants.clone();
    // The checked pure prefix has no host calls or other values. Ownership
    // of the original close scope and the new worker pool is outside Vm.
    drop(vm);
    #[cfg(test)]
    DETACHED_ROUTE.with(|witness| {
        if let Some(count) = witness.get() {
            witness.set(Some(count.checked_add(1).expect("test route count")));
        }
    });

    let mut pool = SchedulerBinding::Owned(OwnedScheduler::new(1, fs_grants));
    let queue = pool.queue();
    let outcome = queue.submit_typed(
        project.clone(), proof.handoff.worker().module, proof.handoff.worker().name.clone(),
        proof.capture, physical_root, reservation,
    ).ok_or_else(|| failure(entry, proof.launch.span, "E_TYPED_TASK_ADMISSION"))
        .and_then(|observe| observe.subscribe(queue.identity())
            .map_err(|code| failure(entry, proof.wait.span, code)))
        .and_then(|result| Frame { program: project.clone(), plan, carry: proof.carry, result }
            .wait_resume(project, entry));

    let result = match outcome {
        Ok(value) => {
            let SchedulerBinding::Owned(pool) = pool else { unreachable!("fresh typed scalar pool") };
            match pool.finish() {
                Some((_, 0)) => Ok(value),
                _ => Err(diagnose(failure(entry, entry.span, "E_ROOT_DRAIN_STATE"))),
            }
        }
        Err(error) => finish_error(project, close, &mut pool, error, terminal),
    };
    if result.is_ok() {
        if let Some(stats) = join_stats { stats.write_summary(); }
    }
    result
}

fn finish_error(
    project: &CheckedProject,
    close: CloseScope,
    pool: &mut SchedulerBinding,
    original: RuntimeError,
    terminal: Option<Unretired<'_>>,
) -> Result<i32, FreshCliFailure> {
    use crate::scheduler::ordinary_error::Debt;
    let now = Instant::now();
    let until = now.checked_add(ROOT_ERROR_GRACE).unwrap_or(now);
    let mut drained = close.on_error_until(original.diagnostic(project), until);
    let SchedulerBinding::Owned(pool) = pool else { unreachable!("fresh typed scalar owner") };
    let mut owner = pool.ordinary_error_owner();
    let proof = if drained.status == DrainStatus::Quiet {
        owner.retire_until(until)
    } else {
        Err(Debt::Timeout)
    };
    match proof {
        Ok(proof) if proof.panicked != 0 => drained.diagnostics.push(Diagnostic::error_code(
            None, crate::Span::default(), "E_ROOT_DRAIN_STATE",
            "an owned typed worker panicked before physical retirement",
        )),
        Ok(_) => {}
        Err(debt) => {
            append_ordinary_error_debt(&mut drained.diagnostics, &debt);
            if let Some(terminal) = terminal {
                // The stock executable may not give up its unproved owner.
                match terminal(&drained.diagnostics) {}
            }
        }
    }
    Err(FreshCliFailure::Run(drained.diagnostics))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{driver::{build_fresh_cli_run_source, build_fresh_cli_source}, manifest::Project};
    use std::{fs::{self, OpenOptions}, io::Write, os::windows::fs::{MetadataExt, OpenOptionsExt},
        path::{Component, PathBuf, Prefix}};

    struct RouteWitness;

    impl RouteWitness {
        fn arm() -> Self {
            DETACHED_ROUTE.with(|witness| {
                assert!(witness.get().is_none(), "one stock route witness per thread");
                witness.set(Some(0));
            });
            Self
        }

        fn count(&self) -> usize {
            DETACHED_ROUTE.with(|witness| witness.get().expect("armed route witness"))
        }
    }

    impl Drop for RouteWitness {
        fn drop(&mut self) {
            DETACHED_ROUTE.with(|witness| witness.set(None));
        }
    }

    #[test]
    #[ignore = "requires empty local runner-owned WANG_TEST_TYPED_SCALAR_ROOT"]
    fn stock_typed_nonadjacent_scalar_frame_rebinds_and_resumes_without_a_vm() {
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
        let root = PathBuf::from(std::env::var_os("WANG_TEST_TYPED_SCALAR_ROOT")
            .expect("runner-owned typed scalar test root"));
        assert!(root.is_absolute());
        assert!(matches!(root.components().next(), Some(Component::Prefix(prefix))
            if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))));
        assert!(root.components().all(|part| !matches!(part, Component::ParentDir)));
        for ancestor in root.ancestors() {
            let metadata = fs::symlink_metadata(ancestor).unwrap();
            assert!(metadata.is_dir() && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0);
            let manifest = ancestor.join("wang.toml");
            assert!(matches!(fs::symlink_metadata(&manifest), Err(error)
                if error.kind() == std::io::ErrorKind::NotFound),
                "runner fixture must not inherit a Wang manifest: {}", manifest.display());
        }
        assert!(fs::read_dir(&root).unwrap().next().is_none());
        for (name, binding, check, wants_frame, expected) in [
            ("wrap", "let", "", true, Ok(i32::MIN)),
            ("ordinary", "var", "", false, Ok(i32::MIN)),
            ("failed", "let", "Assert(false);", true, Err("E_TYPED_TASK_FAILED")),
        ] {
            let path = root.join(format!("{name}.wang"));
            let source = format!(r#"
                async fn worker(n: int32) -> int32 {{ {check} return n; }}
                fn main() -> int32 {{
                    let ticket: Task<int32> = Task.Launch(worker, 2147483647);
                    {binding} carried: int32 = 1;
                    let observed: int32 = await ticket;
                    return carried + observed;
                }}
            "#);
            assert!(source.len() < 1024);
            // CREATE_NEW prevents overwrite. Even if discovery or checking
            // panics, this exact handle deletes only the file it created.
            let mut file = OpenOptions::new().create_new(true).write(true)
                .share_mode(7).custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(&path).unwrap();
            file.write_all(source.as_bytes()).unwrap();
            file.flush().unwrap();
            let project = Project::discover(&path).unwrap();
            let (original, _) = build_fresh_cli_source(&project, None).unwrap().into_parts();
            let stock = build_fresh_cli_run_source(&path, None)
                .unwrap_or_else(|error| panic!("{:?}", error.into_diagnostics()));
            drop(file);
            assert!(fs::read_dir(&root).unwrap().next().is_none(), "owned fixture residue");
            assert_eq!(Plan::prove(&original).is_some(), wants_frame);
            if let Some(plan) = Plan::prove(&original) {
                let cloned = Arc::new((*original).clone());
                let other = cloned.functions.get(&cloned.main_key().unwrap()).unwrap();
                assert!(plan.rebind(&cloned, other).is_none(), "a shared checked cache is not original Arc custody");
            }
            let witness = RouteWitness::arm();
            let actual = Vm::<StdHost>::run_fresh_cli_run_source(stock, Vec::new(), |errors| {
                panic!("scalar worker should retire: {errors:?}")
            });
            assert_eq!(witness.count(), if wants_frame { 1 } else { 0 }, "{name}: exact post-drop route");
            match (actual, expected) {
                (Ok(actual), Ok(wanted)) => assert_eq!(actual, wanted),
                (Err(FreshCliFailure::Run(errors)), Err(code)) => {
                    assert_eq!(errors[0].code.as_deref(), Some(code));
                    assert_eq!(errors.len(), 1, "the pool should be physically joined");
                }
                (other, expected) => panic!("unexpected stock typed result: {other:?}, {expected:?}"),
            }
        }
    }
}
