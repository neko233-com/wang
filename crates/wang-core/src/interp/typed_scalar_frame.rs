//! Bounded checked regions for one stock non-adjacent scalar await. This frame
//! cannot retain Wang locals, a VM, a callable value or an unchecked stack.

use super::*;
use super::super::{PublicationEffect, TraceFrame};
use crate::ast::BinOp;
use crate::builtins::typed_result::{CompletionSubscription, RootThread};

use crate::ir::{
    CheckedScalarContinuation, CheckedScalarShape, Integer, ScalarContinuationBinding,
    ScalarContinuationCondition, ScalarContinuationExit, ScalarContinuationExpr,
    ScalarContinuationOp, ScalarContinuationRegion,
};
use crate::scheduler::OwnedScheduler;
use crate::types::IntTy;
use std::sync::Weak;

const ARITHMETIC: Integer = Integer::Signed(IntTy::I32);

#[cfg(test)]
thread_local! {
    static DETACHED_ROUTE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

const MAX_SLOTS: usize = CheckedScalarShape::SLOT_CAPACITY;
type Slot = usize;

fn scalar(expr: &ScalarContinuationExpr, slots: &Slots) -> Option<i32> {
    match expr.operation() {
        ScalarContinuationOp::Literal(bits) => Some(*bits),
        ScalarContinuationOp::Read(slot) => slots.0[*slot],
        ScalarContinuationOp::Arithmetic(op, left, right) => {
            ARITHMETIC.arithmetic(*op, i64::from(scalar(left, slots)?), i64::from(scalar(right, slots)?))
                .ok().and_then(|bits| i32::try_from(bits).ok())
        }
    }
}

fn condition(condition: &ScalarContinuationCondition, slots: &Slots) -> Option<bool> {
    match condition {
        ScalarContinuationCondition::Literal(_, value) => Some(*value),
        ScalarContinuationCondition::Compare(_, op, left, right) => {
            let (left, right) = (scalar(left, slots)?, scalar(right, slots)?);
            Some(match op {
                BinOp::Eq => left == right, BinOp::Ne => left != right,
                BinOp::Lt => left < right, BinOp::Le => left <= right,
                BinOp::Gt => left > right, BinOp::Ge => left >= right,
                _ => return None,
            })
        }
    }
}

struct Slots([Option<i32>; MAX_SLOTS]);

impl Slots {
    fn put(&mut self, slot: Slot, value: i32) -> Option<()> {
        let target = self.0.get_mut(slot)?;
        if target.is_some() { return None; }
        *target = Some(value);
        Some(())
    }

    fn execute_bindings(&mut self, builds: &[ScalarContinuationBinding]) -> Option<()> {
        for build in builds {
            let value = scalar(build.init(), self)?;
            self.put(build.slot(), value)?;
        }
        Some(())
    }

    fn retain(&mut self, exact: u16) {
        for (slot, value) in self.0.iter_mut().enumerate() {
            if exact & (1 << slot) == 0 { *value = None; }
        }
    }

    fn mask(&self) -> u16 {
        self.0.iter().enumerate().fold(0, |mask, (slot, value)| {
            if value.is_some() { mask | (1 << slot) } else { mask }
        })
    }
}

fn run_region(region: &ScalarContinuationRegion, slots: &mut Slots) -> Option<i32> {
    slots.execute_bindings(region.bindings())?;
    match region.terminal() {
        ScalarContinuationExit::Return(value) => scalar(value, slots),
        ScalarContinuationExit::Branch { condition: guard, yes, no } => {
            if condition(guard, slots)? { run_region(yes, slots) } else { run_region(no, slots) }
        }
    }
}

pub(super) struct Plan {
    original: Weak<CheckedProject>,
    shape: CheckedScalarShape,
}

impl Plan {
    pub(super) fn prove(project: &Arc<CheckedProject>) -> Option<Self> {
        let entry = project.functions.get(&project.main_key()?)?;
        let proof = CheckedScalarContinuation::checked(project, entry)?;
        Some(Self { original: Arc::downgrade(project), shape: proof.into_shape() })
    }

    fn rebind<'p>(&self, project: &'p Arc<CheckedProject>, entry: &'p FnDef) -> Option<CheckedScalarContinuation<'p>> {
        if !Arc::ptr_eq(&self.original.upgrade()?, project) { return None; }
        let proof = CheckedScalarContinuation::checked(project, entry)?;
        (proof.shape() == &self.shape).then_some(proof)
    }
}

struct Frame {
    program: Arc<CheckedProject>,
    plan: Plan,
    live: Slots,
    result: CompletionSubscription,
}

impl Frame {
    fn wait_resume(self, active: &Arc<CheckedProject>, entry: &FnDef) -> Result<i32, RuntimeError> {
        let Frame { program, plan, mut live, result } = self;
        let state = || failure(entry, entry.span, "E_TYPED_TASK_STATE");
        if !Arc::ptr_eq(&program, active) || live.mask() != plan.shape.live_mask() {
            return Err(state());
        }
        let wait_span = plan.rebind(active, entry).ok_or_else(state)?.await_expr().span;
        // No VM call frame, only the exact live scalar slots. The stock
        // process root, not a scheduler worker, synchronously waits.
        let observed = result.wait_on_root(ROOT_ERROR_GRACE)
            .map_err(|code| failure(entry, wait_span, code))?;
        let proof = plan.rebind(active, entry).ok_or_else(state)?;
        live.put(proof.shape().result_slot(), observed).ok_or_else(state)?;
        run_region(proof.shape().suffix(), &mut live).ok_or_else(state)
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
        .ok_or_else(|| diagnose(failure(entry, proof.launch_expr().span, "E_TYPED_TASK_OWNER")))?;
    // All prefix operations are pure, bounded and total. Stage them before
    // admission; no discarded branch or released VM has an observable effect.
    let mut live = Slots([None; MAX_SLOTS]);
    live.execute_bindings(proof.shape().prefix())
        .ok_or_else(|| diagnose(failure(entry, proof.launch_expr().span, "E_TYPED_TASK_STATE")))?;
    live.retain(proof.shape().live_mask());
    vm.publication_phase = PublicationPhase::OneShotMain;
    vm.require_committed_effect(PublicationEffect::Worker, entry.module, proof.launch_expr().span)
        .map_err(diagnose)?;
    let reservation = vm.ordinary_owner.as_ref()
        .filter(|owner| owner.is_fresh_global_free_entry())
        .and_then(|owner| owner.reserve())
        .ok_or_else(|| diagnose(failure(entry, proof.launch_expr().span, "E_TYPED_TASK_ADMISSION")))?;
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
        project.clone(), proof.handoff().worker().module, proof.handoff().worker().name.clone(),
        proof.capture(), physical_root, reservation,
    ).ok_or_else(|| failure(entry, proof.launch_expr().span, "E_TYPED_TASK_ADMISSION"))
        .and_then(|observe| observe.subscribe(queue.identity())
            .map_err(|code| failure(entry, proof.await_expr().span, code)))
        .and_then(|result| Frame { program: project.clone(), plan, live, result }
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
        let sum = "let observed: int32 = await ticket; return carried + observed;";
        let branched = "let bias: int32 = 2; let dead: int32 = 9;\n\
            let observed: int32 = await ticket;\n\
            if (observed >= bias) { let merged: int32 = observed + carried; return merged - bias; }\n\
            else { return bias + carried; }";
        let old = ("int32", "2147483647", "int32", "n");
        let wide = ("int64", "9007199254740993", "int32", "41");
        let adjacent_wide = ("int64", "9007199254740992", "int32", "41");
        let result_above_f64 = ("int64", "9007199254740993", "int64", "n");
        let result_max = ("int64", "9223372036854775807", "int64", "n");
        let result_min = ("int64", "-9223372036854775808", "int64", "n");
        let check_above_f64 = "let observed: int64 = await ticket; Assert(observed == 9007199254740993); Assert(observed != 9007199254740992); return carried;";
        let check_max = "let observed: int64 = await ticket; Assert(observed == 9223372036854775807); return carried;";
        let check_min = "let observed: int64 = await ticket; Assert(observed == -9223372036854775808); return carried;";
        let compare_exact = "Assert(n == 9007199254740993);";
        for (name, binding, check, tail, live_count, expected, (width, capture, result_type, returned)) in [
            ("wrap", "let", "", sum, 1, Ok(i32::MIN), old),
            ("ordinary", "var", "", sum, 0, Ok(i32::MIN), old),
            ("failed", "let", "Assert(false);", sum, 1, Err("E_TYPED_TASK_FAILED"), old),
            ("branched", "let", "", branched, 2, Ok(i32::MAX - 1), old),
            ("wide", "let", compare_exact, sum, 1, Ok(42), wide),
            ("wide_mismatch", "let", compare_exact, sum, 1, Err("E_TYPED_TASK_FAILED"), adjacent_wide),
            ("result_above_f64", "let", "", check_above_f64, 0, Ok(1), result_above_f64),
            ("result_max", "let", "", check_max, 0, Ok(1), result_max),
            ("result_min", "let", "", check_min, 0, Ok(1), result_min),
        ] {
            let path = root.join(format!("{name}.wang"));
            let source = format!(r#"
                async fn worker(n: {width}) -> {result_type} {{ {check} return {returned}; }}
                fn main() -> int32 {{
                    let ticket: Task<{result_type}> = Task.Launch(worker, {capture});
                    {binding} carried: int32 = 1;
                    {tail}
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
            let proof = Plan::prove(&original);
            assert_eq!(proof.as_ref().map(|plan| plan.shape.live_slots().count()).unwrap_or(0), live_count);
            if let Some(plan) = proof {
                let cloned = Arc::new((*original).clone());
                let other = cloned.functions.get(&cloned.main_key().unwrap()).unwrap();
                assert!(plan.rebind(&cloned, other).is_none(), "a shared checked cache is not original Arc custody");
            }
            let witness = RouteWitness::arm();
            let actual = Vm::<StdHost>::run_fresh_cli_run_source(stock, Vec::new(), |errors| {
                panic!("scalar worker should retire: {errors:?}")
            });
            assert_eq!(witness.count(), if live_count > 0 { 1 } else { 0 }, "{name}: exact post-drop route");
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
