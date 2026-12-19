//! Bounded checked regions for one stock non-adjacent scalar await. This frame
//! cannot retain Wang locals, a VM, a callable value or an unchecked stack.

use super::*;
use super::super::{PublicationEffect, TraceFrame};
use crate::ast::BinOp;
use crate::builtins::typed_result::{CompletionSubscription, ResultWidth, RootThread};

use crate::ir::{
    CheckedScalarContinuation, CheckedScalarShape, Integer, ScalarContinuationBinding,
    ScalarContinuationCondition, ScalarContinuationExit, ScalarContinuationExpr,
    ScalarContinuationOp, ScalarContinuationRegion, TypedTaskCapture, stock_wide,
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

enum Shape {
    Int32(CheckedScalarShape),
    Int64(stock_wide::Shape),
}

impl Shape {
    fn live_mask(&self) -> u16 {
        match self { Self::Int32(shape) => shape.live_mask(), Self::Int64(shape) => shape.live_mask() }
    }
    fn width(&self) -> ResultWidth {
        match self { Self::Int32(_) => ResultWidth::I32, Self::Int64(_) => ResultWidth::I64 }
    }
}

enum Proof<'p> {
    Int32(CheckedScalarContinuation<'p>),
    Int64(stock_wide::Proof<'p>),
}

impl<'p> Proof<'p> {
    fn checked(project: &'p CheckedProject, entry: &'p FnDef) -> Option<Self> {
        if let Some(proof) = CheckedScalarContinuation::checked(project, entry) {
            Some(Self::Int32(proof))
        } else {
            stock_wide::checked(project, entry).map(Self::Int64)
        }
    }
    fn into_shape(self) -> Shape {
        match self {
            Self::Int32(proof) => Shape::Int32(proof.into_shape()),
            Self::Int64(proof) => Shape::Int64(proof.shape),
        }
    }
    fn matches(&self, shape: &Shape) -> bool {
        match (self, shape) {
            (Self::Int32(proof), Shape::Int32(shape)) => proof.shape() == shape,
            (Self::Int64(proof), Shape::Int64(shape)) => &proof.shape == shape,
            _ => false,
        }
    }
    fn handoff(&self) -> &crate::ir::CheckedTypedHandoff<'p> {
        match self { Self::Int32(p) => p.handoff(), Self::Int64(p) => &p.handoff }
    }
    fn launch_expr(&self) -> &'p crate::ast::Expr {
        match self { Self::Int32(p) => p.launch_expr(), Self::Int64(p) => p.launch }
    }
    fn await_expr(&self) -> &'p crate::ast::Expr {
        match self { Self::Int32(p) => p.await_expr(), Self::Int64(p) => p.wait }
    }
    fn capture(&self) -> TypedTaskCapture {
        match self { Self::Int32(p) => p.capture(), Self::Int64(p) => p.capture }
    }
    fn prefix(&self) -> &[ScalarContinuationBinding] {
        match self { Self::Int32(p) => p.shape().prefix(), Self::Int64(p) => p.shape.prefix() }
    }
}

pub(super) struct Plan {
    original: Weak<CheckedProject>,
    shape: Shape,
}

impl Plan {
    pub(super) fn prove(project: &Arc<CheckedProject>) -> Option<Self> {
        let entry = project.functions.get(&project.main_key()?)?;
        let proof = Proof::checked(project, entry)?;
        Some(Self { original: Arc::downgrade(project), shape: proof.into_shape() })
    }

    fn rebind<'p>(&self, project: &'p Arc<CheckedProject>, entry: &'p FnDef) -> Option<Proof<'p>> {
        if !Arc::ptr_eq(&self.original.upgrade()?, project) { return None; }
        let proof = Proof::checked(project, entry)?;
        proof.matches(&self.shape).then_some(proof)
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
        let diagnose = |code| failure(entry, wait_span, code);
        match plan.shape.width() {
            ResultWidth::I32 => {
                let observed = result.wait_on_root(ROOT_ERROR_GRACE).map_err(diagnose)?;
                let Some(Proof::Int32(proof)) = plan.rebind(active, entry) else { return Err(state()); };
                live.put(proof.shape().result_slot(), observed).ok_or_else(state)?;
                run_region(proof.shape().suffix(), &mut live).ok_or_else(state)
            }
            ResultWidth::I64 => {
                // Only a genuine retired I64 payload reaches the typed
                // equality terminal. No failure or cancelled result is
                // represented by false, zero or an alternate resume edge.
                let observed = result.wait_on_root_int64(ROOT_ERROR_GRACE).map_err(diagnose)?;
                let Some(Proof::Int64(proof)) = plan.rebind(active, entry) else { return Err(state()); };
                run_region(proof.shape.select(observed), &mut live).ok_or_else(state)
            }
            ResultWidth::Record => Err(state()),
        }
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
    live.execute_bindings(proof.prefix())
        .ok_or_else(|| diagnose(failure(entry, proof.launch_expr().span, "E_TYPED_TASK_STATE")))?;
    live.retain(plan.shape.live_mask());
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
    let width = plan.shape.width();
    let outcome = queue.submit_typed_width(
        project.clone(), proof.handoff().worker().module, proof.handoff().worker().name.clone(),
        proof.capture(), physical_root, width, reservation,
    ).ok_or_else(|| failure(entry, proof.launch_expr().span, "E_TYPED_TASK_ADMISSION"))
        .and_then(|observe| observe.subscribe_width(queue.identity(), width)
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

    const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;

    fn fixture_root() -> PathBuf {
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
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
        root
    }

    #[test]
    #[ignore = "requires empty local runner-owned WANG_TEST_TYPED_SCALAR_ROOT"]
    fn stock_group_cancel_and_join_keeps_its_sibling_in_one_owned_pool() {
        let root = fixture_root();
        for (name, check) in [("success", ""), ("peer_hard", "Assert(false);")] {
            let source = format!(r#"
                async fn first(n: int32) -> int32 {{ return n; }}
                async fn peer(n: int32) -> int32 {{ {check} return n; }}
                fn main() -> int32 {{
                    let head: Task<int32> = Task.Launch(first, 7);
                    let tail: Task<int32> = Task.Launch(peer, 9);
                    let stopped: bool = Task.CancelAndJoin(head);
                    let kept: int32 = await tail;
                    return match (stopped) {{ true => kept + 100, false => kept }};
                }}
            "#);
            assert!(source.len() < 1024, "{name}: fixture is {} bytes", source.len());
            let path = root.join(format!("group_cancel_{name}.wang"));
            let mut file = OpenOptions::new().create_new(true).write(true)
                .share_mode(7).custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(&path).unwrap();
            file.write_all(source.as_bytes()).unwrap();
            file.flush().unwrap();
            let project = Project::discover(&path).unwrap();
            assert!(build_fresh_cli_source(&project, None).is_err(), "nonstock source");
            let stock = build_fresh_cli_run_source(&path, None)
                .unwrap_or_else(|error| panic!("{:?}", error.into_diagnostics()));
            drop(file);
            assert!(fs::read_dir(&root).unwrap().next().is_none(), "owned fixture residue");
            let witness = RouteWitness::arm();
            let (actual, offers) = crate::interp::typed_task::with_scoped_offer_witness(|| {
                Vm::<StdHost>::run_fresh_cli_run_source(stock, Vec::new(), |errors| {
                    panic!("group pool should retire: {errors:?}")
                })
            });
            assert_eq!(offers, 2, "{name}: both original slots precede first observation");
            assert_eq!(witness.count(), 0, "{name}: never detached");
            match (name, actual) {
                // Only the exact cancel-vs-completion race is unconstrained;
                // either exit must contain the live sibling's actual value.
                ("success", Ok(109 | 9)) => {}
                ("peer_hard", Err(FreshCliFailure::Run(errors))) => {
                    assert_eq!(errors.len(), 1, "sibling failure then physical pool retirement");
                    assert_eq!(errors[0].code.as_deref(), Some("E_TYPED_TASK_FAILED"));
                }
                (_, other) => panic!("{name}: unexpected group result {other:?}"),
            }
        }
    }

    #[test]
    #[ignore = "requires empty local runner-owned WANG_TEST_TYPED_SCALAR_ROOT"]
    fn stock_join_all_returns_ordered_results_or_the_original_peer_failure() {
        let root = fixture_root();
        for (name, check) in [("ok", ""), ("peer_failed", "Assert(false);")] {
            let source = format!(r#"
                async fn left(n: int32) -> int32 {{ return n; }}
                async fn right(n: int32) -> int32 {{ {check} return n; }}
                fn main() -> int32 {{
                    let a: Task<int32> = Task.Launch(left, 7);
                    let b: Task<int32> = Task.Launch(right, 9);
                    let all: ReadOnlyList<int32> = Task.JoinAll(a, b);
                    return all[1] - all[0];
                }}
            "#);
            assert!(source.len() < 1024);
            let path = root.join(format!("join_all_{name}.wang"));
            let mut file = OpenOptions::new().create_new(true).write(true)
                .share_mode(7).custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(&path).unwrap();
            file.write_all(source.as_bytes()).unwrap();
            file.flush().unwrap();
            let project = Project::discover(&path).unwrap();
            assert!(build_fresh_cli_source(&project, None).is_err(), "nonstock caller cannot admit group");
            let stock = build_fresh_cli_run_source(&path, None)
                .unwrap_or_else(|error| panic!("{:?}", error.into_diagnostics()));
            drop(file);
            assert!(fs::read_dir(&root).unwrap().next().is_none(), "owned fixture residue");
            let witness = RouteWitness::arm();
            let (actual, offers) = crate::interp::typed_task::with_scoped_offer_witness(|| {
                Vm::<StdHost>::run_fresh_cli_run_source(stock, Vec::new(), |errors| {
                    panic!("JoinAll pool should retire: {errors:?}")
                })
            });
            assert_eq!(offers, 2);
            assert_eq!(witness.count(), 0);
            match (name, actual) {
                ("ok", Ok(2)) => {} // Inverted order would return -2.
                ("peer_failed", Err(FreshCliFailure::Run(errors))) => {
                    let [primary] = errors.as_slice() else { panic!("expected retirement without debt: {errors:?}"); };
                    assert_eq!(primary.code.as_deref(), Some("E_TYPED_TASK_FAILED"));
                    assert_eq!(primary.span.map(|span| span.start),
                        source.find("Task.Launch(right, 9)").map(|start| start as u32));
                }
                (_, other) => panic!("{name}: unexpected JoinAll result {other:?}"),
            }
        }
    }

    #[test]
    #[ignore = "requires empty local runner-owned WANG_TEST_TYPED_SCALAR_ROOT"]
    fn stock_typed_nonadjacent_scalar_frame_rebinds_and_resumes_without_a_vm() {
        let root = fixture_root();
        let sum = "let observed: int32 = await ticket; return carried + observed;";
        let branched = "let bias: int32 = 2; let dead: int32 = 9;\n\
            let observed: int32 = await ticket;\n\
            if (observed >= bias) { let merged: int32 = observed + carried; return merged - bias; }\n\
            else { return bias + carried; }";
        let serial = "let first: int32 = await ticket; let second: Task<int32> = Task.Launch(worker, first); let next: int32 = await second; Assert(next == 2147483647); return carried;";
        let chain = "let a: int32 = await ticket; let t2: Task<int32> = Task.Launch(worker, a); \
            let b: int32 = await t2; let t3: Task<int32> = Task.Launch(worker, b); let c: int32 = await t3; return c;";
        let increment = ("int32", "1", "int32", "n + 1");
        let old = ("int32", "2147483647", "int32", "n");
        let wide = ("int64", "9007199254740993", "int32", "41");
        let adjacent_wide = ("int64", "9007199254740992", "int32", "41");
        let result_above_f64 = ("int64", "9007199254740993", "int64", "n");
        let result_max = ("int64", "9223372036854775807", "int64", "n");
        let result_min = ("int64", "-9223372036854775808", "int64", "n");
        let check_above_f64 = "let observed: int64 = await ticket; Assert(observed == 9007199254740993); Assert(observed != 9007199254740992); return carried;";
        let check_max = "let observed: int64 = await ticket; Assert(observed == 9223372036854775807); return carried;";
        let split_wide = "let observed: int64 = await ticket; if (observed == 9007199254740993) { return carried + 40; } else { return carried + 70; }";
        let split_min = "let observed: int64 = await ticket; if (observed == -9223372036854775808) { return carried + 80; } else { return carried; }";
        let other_wide_result = ("int64", "9007199254740992", "int64", "n");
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
            ("split_wide", "let", "", split_wide, 1, Ok(41), result_above_f64),
            ("split_wide_other", "let", "", split_wide, 1, Ok(71), other_wide_result),
            ("split_min", "let", "", split_min, 1, Ok(81), result_min),
            ("split_wide_failed", "let", "Assert(false);", split_wide, 1, Err("E_TYPED_TASK_FAILED"), result_above_f64),
            ("join_result_ok", "let", "", "", 0, Ok(7), old),
            ("join_result_authored_err", "let", "Assert(false);", "", 0, Ok(1), old),
            ("join_result_unclassified", "let", "Assert(n == 8);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("join_result_serial_err", "let", "Assert(false);", "", 0, Ok(12), old),
            ("join_result_serial_ok", "let", "", "", 0, Ok(0), old),
            ("join_result_serial_hard", "let", "Assert(n == 8);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("join_result_lexical", "let", "Assert(false);", "", 0, Ok(3), old),
            ("join_result_path_yes", "let", "Assert(false);", "", 0, Ok(2), old),
            ("join_result_path_no", "let", "Assert(false);", "", 0, Ok(3), old),
            ("join_result_path_hard", "let", "Assert(n == 8);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("join_result_nested_yes", "let", "Assert(false);", "", 0, Ok(2), old),
            ("join_result_nested_empty", "let", "Assert(false);", "", 0, Ok(4), old),
            ("join_result_range", "let", "Assert(false);", "", 0, Ok(4), old),
            ("join_result_range_equal", "let", "Assert(false);", "", 0, Ok(1), old),
            ("join_result_range_reverse", "let", "Assert(false);", "", 0, Ok(1), old),
            ("join_result_range_top", "let", "Assert(false);", "", 0, Ok(2), old),
            ("join_result_range_hard", "let", "Assert(n != 1);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("join_result_range_budget", "let", "Assert(false);", "", 0, Err("E_TYPED_TASK_RANGE_BUDGET"), old),
            ("join_result_cancel_owned", "let", "", "", 0, Ok(0), old),
            ("join_result_i64_precise", "let", "", "", 0, Ok(37), old),
            ("join_result_i64_min", "let", "", "", 0, Ok(37), old),
            ("join_result_i64_max", "let", "", "", 0, Ok(37), old),
            ("join_result_i64_err", "let", "Assert(false);", "", 0, Ok(1), old),
            ("group_ok", "let", "", "", 0, Ok(7), old),
            ("group_four", "let", "", "", 0, Ok(4), old),
            ("group_depend_ok", "let", "", "", 0, Ok(7), old),
            ("group_depend_first", "let", "Assert(n != 10);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("group_depend_second", "let", "Assert(n != 3);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("group_four_failed_middle", "let", "Assert(n > 1);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("group_first", "let", "Assert(n == 3);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("group_second", "let", "Assert(n == 10);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("group_both", "let", "Assert(false);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("serial_ok", "let", "", serial, 0, Ok(1), old),
            ("serial_chain", "let", "", chain, 0, Ok(4), increment),
            ("serial_failed_middle", "let", "Assert(n == 1);", chain, 0, Err("E_TYPED_TASK_FAILED"), increment),
            ("serial_failed_first", "let", "Assert(false);", serial, 0, Err("E_TYPED_TASK_FAILED"), old),
            ("join_true", "let", "", "", 0, Ok(19), old),
            ("join_false", "let", "", "", 0, Ok(29), old),
            ("join_worker_failed", "let", "Assert(false);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("record_ok", "let", "", "", 0, Ok(16), old),
            ("record_failed", "let", "Assert(false);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("helper_ok", "let", "", "", 0, Ok(7), old),
            ("helper_failed", "let", "Assert(false);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("helper_recoverable_ok", "let", "", "", 0, Ok(17), old),
            ("helper_recoverable_err", "let", "Assert(false);", "", 0, Ok(11), old),
            ("helper_recoverable_hard", "let", "Assert(n != 7);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("helper_recoverable_unselected", "let", "Assert(false);", "", 0, Ok(18), old),
            ("helper_window_independent", "let", "", "", 0, Ok(15), old),
            ("helper_window_dependent", "let", "", "", 0, Ok(9), old),
            ("helper_window_first_hard", "let", "Assert(n != 7);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("helper_window_second_hard", "let", "Assert(n != 8);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("helper_window_alternating", "let", "", "", 0, Ok(15), old),
            ("helper_window_alternating_hard", "let", "Assert(n != 7);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("helper_window_nested_target", "let", "", "", 0, Err("E_TYPED_TASK_EXECUTOR"), old),
            ("helper_range_repeated", "let", "", "", 0, Ok(11), old),
            ("helper_range_empty", "let", "", "", 0, Ok(1), old),
            ("helper_range_budget_shared", "let", "", "", 0, Err("E_TYPED_TASK_RANGE_BUDGET"), old),
            ("helper_range_hard", "let", "Assert(n != 1);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("helper_mixed_root", "let", "", "", 0, Ok(10), old),
            ("helper_mixed_root_hard", "let", "Assert(n != 7);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("helper_mixed_helper_hard", "let", "", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("helper_mixed_choice_yes", "let", "Assert(n > 5);", "", 0, Ok(9), old),
            ("helper_mixed_choice_no", "let", "Assert(n > 5);", "", 0, Ok(4), old),
            ("helper_mixed_choice_hard", "let", "Assert(n <= 5);", "", 0, Err("E_TYPED_TASK_FAILED"), old),
            ("text_same", "let", "", "", 0, Ok(7), ("string", "森林", "int32", "")),
            ("text_distinct", "let", "", "", 0, Ok(9), ("string", "森琳", "int32", "")),
            ("text_over_limit", "let", "", "", 0, Err("E_TYPED_TASK_CAPTURE_LENGTH"), ("string", "森林", "int32", "")),
        ] {
            let path = root.join(format!("{name}.wang"));
            let source = if name.starts_with("join_result_i64_") {
                let bits = match name {
                    "join_result_i64_min" => i64::MIN,
                    "join_result_i64_max" => i64::MAX,
                    _ => 9_007_199_254_740_993,
                };
                let rejects = name == "join_result_i64_err";
                format!(r#"
                    async fn worker(n: int64) -> int64 {{ {check} return n; }}
                    fn same(n: int64, want: int64, rejects: bool) -> int32 {{
                        Assert(n == want); Assert(!rejects); return 37;
                    }}
                    fn rejected(code: int32, rejects: bool) -> int32 {{
                        Assert(rejects); Assert(code == 1); return code;
                    }}
                    fn decode(v: Result<int64, int32>, want: int64, rejects: bool) -> int32 {{
                        return match (v) {{
                            Result.Ok(n) => same(n, want, rejects),
                            Result.Error(code) => rejected(code, rejects),
                        }};
                    }}
                    fn main() -> int32 {{
                        let expected: int64 = {bits};
                        let t: Task<int64> = Task.Launch(worker, expected);
                        let r = Task.JoinResult(t);
                        return decode(r, expected, {rejects});
                    }}
                "#).lines().map(str::trim).collect::<Vec<_>>().join("\n")
            } else if name == "join_result_cancel_owned" {
                r#"
                    async fn worker(n: int32) -> int32 { return n + 1; }
                    fn main() -> int32 {
                        let t: Task<int32> = Task.Launch(worker, 7);
                        let cancelled: bool = Task.CancelAndJoin(t);
                        var marker: int32 = 2;
                        if (cancelled) { marker = 1; }
                        let u: Task<int32> = Task.Launch(worker, marker);
                        let n = await u;
                        return n;
                    }
                "#.to_owned()
            } else if name.starts_with("join_result_range") {
                let (start, end) = match name {
                    "join_result_range_equal" => (3, 3),
                    "join_result_range_reverse" => (5, 3),
                    "join_result_range_top" => (i32::MAX - 1, i32::MAX),
                    "join_result_range_budget" => (0, 33),
                    _ => (0, 3),
                };
                format!(r#"
                    async fn worker(n: int32) -> int32 {{ {check} return n; }}
                    async fn increment(n: int32) -> int32 {{ return n + 1; }}
                    fn main() -> int32 {{
                        let start: int32 = {start};
                        let end: int32 = {end};
                        var sum: int32 = 0;
                        for i in start..end {{
                            let t: Task<int32> = Task.Launch(worker, i);
                            let r = Task.JoinResult(t);
                            sum += match (r) {{ Result.Ok(n) => n, Result.Error(code) => code }};
                        }}
                        let v: Task<int32> = Task.Launch(increment, sum);
                        let done = await v;
                        return done;
                    }}
                "#)
            } else if name.starts_with("join_result_nested_") {
                let initial = if name == "join_result_nested_yes" { 12 } else { 1 };
                format!(r#"
                    async fn rejected(n: int32) -> int32 {{ {check} return n; }}
                    async fn next(n: int32) -> int32 {{ return n + 1; }}
                    fn main() -> int32 {{
                        var seed: int32 = {initial};
                        if (seed > 0) {{
                            if (seed > 10) {{
                                let t: Task<int32> = Task.Launch(rejected, seed);
                                let a = Task.JoinResult(t);
                                seed = match (a) {{ Result.Ok(x) => x, Result.Error(reason) => reason }};
                            }} else {{ seed = seed + 2; }}
                        }} else {{ seed = 9; }}
                        let v: Task<int32> = Task.Launch(next, seed);
                        let n = await v;
                        return n;
                    }}
                "#)
            } else if name.starts_with("join_result_path_") {
                let initial = if name == "join_result_path_no" { 1 } else { 12 };
                format!(r#"
                    async fn rejected(n: int32) -> int32 {{ {check} return n; }}
                    async fn next(n: int32) -> int32 {{ return n + 1; }}
                    fn main() -> int32 {{
                        var seed: int32 = {initial};
                        if (seed > 10) {{
                            let t: Task<int32> = Task.Launch(rejected, seed);
                            let a = Task.JoinResult(t);
                            seed = match (a) {{ Result.Ok(x) => x, Result.Error(reason) => reason }};
                        }} else {{
                            let t: Task<int32> = Task.Launch(next, seed);
                            let a = Task.JoinResult(t);
                            seed = match (a) {{ Result.Ok(x) => x, Result.Error(reason) => reason }};
                        }}
                        let v: Task<int32> = Task.Launch(next, seed);
                        let n = await v;
                        return n;
                    }}
                "#)
            } else if name == "join_result_lexical" {
                format!(r#"
                    async fn reject(n: int32) -> int32 {{ {check} return n; }}
                    async fn next(n: int32) -> int32 {{ return n + 1; }}
                    fn main() -> int32 {{
                        var seed: int32 = 0;
                        {{
                            let t: Task<int32> = Task.Launch(reject, 6);
                            let a = Task.JoinResult(t);
                            seed = match (a) {{ Result.Ok(n) => n, Result.Error(code) => code }};
                            {{
                                let u: Task<int32> = Task.Launch(next, seed);
                                let b = Task.JoinResult(u);
                                seed = match (b) {{ Result.Ok(n) => n, Result.Error(code) => code }};
                            }}
                        }}
                        let v: Task<int32> = Task.Launch(next, seed);
                        let n = await v;
                        return n;
                    }}
                "#)
            } else if name.starts_with("join_result_serial_") {
                format!(r#"
                    async fn first(n: int32) -> int32 {{ {check} return n; }}
                    async fn second(n: int32) -> int32 {{ return n * 2; }}
                    fn main() -> int32 {{
                        let ticket: Task<int32> = Task.Launch(first, 12);
                        let a: Result<int32, int32> = Task.JoinResult(ticket);
                        var seed: int32 = match (a) {{ Result.Ok(value) => value, Result.Error(reason) => reason }};
                        if (seed == 1) {{ seed = seed + 5; }} else {{ seed = 0; }}
                        let next: Task<int32> = Task.Launch(second, seed);
                        let b: Result<int32, int32> = Task.JoinResult(next);
                        return match (b) {{ Result.Ok(value) => value, Result.Error(reason) => reason }};
                    }}
                "#)
            } else if name.starts_with("join_result_") {
                format!(r#"
                    async fn worker(n: int32) -> int32 {{ {check} return n; }}
                    fn main() -> int32 {{
                        let ticket: Task<int32> = Task.Launch(worker, 7);
                        let result: Result<int32, int32> = Task.JoinResult(ticket);
                        return match (result) {{
                            Result.Ok(value) => value,
                            Result.Error(reason) => reason,
                        }};
                    }}
                "#)
            } else if name.starts_with("group_depend") {
                format!(r#"
                    async fn worker(n: int32) -> int32 {{ {check} return n; }}
                    fn main() -> int32 {{
                        let t0: Task<int32> = Task.Launch(worker, 10);
                        let t1: Task<int32> = Task.Launch(worker, 3);
                        let a0: int32 = await t0;
                        let t2: Task<int32> = Task.Launch(worker, a0);
                        let a1: int32 = await t1;
                        let a2: int32 = await t2;
                        return a2 - a1;
                    }}
                "#)
            } else if name.starts_with("group_four") {
                format!(r#"
                    async fn worker(n: int32) -> int32 {{ {check} return n; }}
                    fn main() -> int32 {{
                        let t0: Task<int32> = Task.Launch(worker, 2);
                        let t1: Task<int32> = Task.Launch(worker, 1);
                        let t2: Task<int32> = Task.Launch(worker, 4);
                        let t3: Task<int32> = Task.Launch(worker, 3);
                        let a0: int32 = await t0;
                        let a1: int32 = await t1;
                        let a2: int32 = await t2;
                        let a3: int32 = await t3;
                        return (a0 + a1) + (a2 - a3);
                    }}
                "#)
            } else if name.starts_with("group_") {
                format!(r#"
                    async fn worker(n: int32) -> int32 {{ {check} return n; }}
                    fn main() -> int32 {{
                        let first: Task<int32> = Task.Launch(worker, 10);
                        let second: Task<int32> = Task.Launch(worker, 3);
                        let a: int32 = await first;
                        let b: int32 = await second;
                        return a - b;
                    }}
                "#)
            } else if name.starts_with("helper_mixed_choice_") {
                let start = if name == "helper_mixed_choice_no" { 2 } else { 7 };
                format!(r#"
                    async fn inc(n: int32) -> int32 {{ return n + 1; }}
                    async fn left(n: int32) -> int32 {{ {check} return n + 1; }}
                    async fn right(n: int32) -> int32 {{ Assert(n <= 5); return n - 1; }}
                    fn up(n: int32) -> int32 {{
                        let t: Task<int32> = Task.Launch(left, n);
                        let r = Task.JoinResult(t);
                        return match (r) {{ Result.Ok(v) => v, Result.Error(e) => e }};
                    }}
                    fn down(n: int32) -> int32 {{
                        let t: Task<int32> = Task.Launch(right, n);
                        let r = Task.JoinResult(t);
                        return match (r) {{ Result.Ok(v) => v, Result.Error(e) => e }};
                    }}
                    fn main() -> int32 {{
                        let first: Task<int32> = Task.Launch(inc, {start});
                        let seed = await first;
                        if (seed > 5) {{
                            let local = up(seed);
                            let more = up(local);
                        }} else {{
                            let local = down(seed);
                        }}
                        let last: Task<int32> = Task.Launch(inc, seed);
                        let value = await last;
                        return value;
                    }}
                "#).lines().map(str::trim).collect::<Vec<_>>().join("\n")
            } else if name.starts_with("helper_mixed_") {
                let rejection = if name == "helper_mixed_helper_hard" { "Assert(n != 8);" } else { "Assert(false);" };
                format!(r#"
                    async fn inc(n: int32) -> int32 {{ {check} return n + 1; }}
                    async fn reject(n: int32) -> int32 {{ {rejection} return n; }}
                    fn decorate(n: int32) -> int32 {{
                        let task: Task<int32> = Task.Launch(reject, n);
                        let observed = Task.JoinResult(task);
                        return match (observed) {{ Result.Ok(v) => v, Result.Error(e) => n + e }};
                    }}
                    fn main() -> int32 {{
                        let first: Task<int32> = Task.Launch(inc, 7);
                        let seed = await first;
                        let middle = decorate(seed);
                        let last: Task<int32> = Task.Launch(inc, middle);
                        let value = await last;
                        return value;
                    }}
                "#).lines().map(str::trim).collect::<Vec<_>>().join("\n")
            } else if name.starts_with("helper_range_") {
                let (first, second) = match name {
                    "helper_range_empty" => (0, "0"),
                    "helper_range_budget_shared" => (17, "16"),
                    _ => (2, "first"),
                };
                format!(r#"
                    async fn worker(n: int32) -> int32 {{ {check} return n + 1; }}
                    fn convert(n: int32) -> int32 {{
                        let start: int32 = 0;
                        var sum: int32 = 0;
                        for i in start..n {{
                            let t: Task<int32> = Task.Launch(worker, i);
                            let r = Task.JoinResult(t);
                            sum += match (r) {{ Result.Ok(v) => v, Result.Error(e) => e }};
                        }}
                        let last: Task<int32> = Task.Launch(worker, sum);
                        let r = Task.JoinResult(last);
                        return match (r) {{ Result.Ok(v) => v, Result.Error(e) => e }};
                    }}
                    fn main() -> int32 {{
                        let first = convert({first});
                        let second = convert({second});
                        return second;
                    }}
                "#).lines().map(str::trim).collect::<Vec<_>>().join("\n")
            } else if name.starts_with("helper_window_alternating") || name == "helper_window_nested_target" {
                let nested = if name == "helper_window_nested_target" { "alpha(seed)" } else { "seed" };
                format!(r#"
                    async fn increment(n: int32) -> int32 {{ return n + 1; }}
                    async fn twice(n: int32) -> int32 {{ {check} return n * 2; }}
                    fn zeta(n: int32) -> int32 {{
                        let t: Task<int32> = Task.Launch(increment, n);
                        let r = Task.JoinResult(t);
                        let seed = match (r) {{ Result.Ok(v) => v, Result.Error(e) => e }};
                        return {nested};
                    }}
                    fn alpha(n: int32) -> int32 {{
                        let t: Task<int32> = Task.Launch(twice, n);
                        let r = Task.JoinResult(t);
                        return match (r) {{ Result.Ok(v) => v, Result.Error(e) => e }};
                    }}
                    fn main() -> int32 {{
                        let first = zeta(6);
                        let second = alpha(first);
                        let third = zeta(second);
                        return third;
                    }}
                "#).lines().map(str::trim).collect::<Vec<_>>().join("\n")
            } else if name.starts_with("helper_window_") {
                let input = if name == "helper_window_independent" { "14" } else { "first" };
                let tail = if name == "helper_window_second_hard" {
                    "let last = convert(second); return last;"
                } else { "return second;" };
                format!(r#"
                    async fn worker(n: int32) -> int32 {{ {check} return n + 1; }}
                    fn convert(n: int32) -> int32 {{
                        let t: Task<int32> = Task.Launch(worker, n);
                        let r = Task.JoinResult(t);
                        return match (r) {{ Result.Ok(v) => v, Result.Error(e) => e }};
                    }}
                    fn main() -> int32 {{
                        let first = convert(7);
                        let second = convert({input});
                        {tail}
                    }}
                "#)
            } else if name.starts_with("helper_recoverable_") {
                let input = if name == "helper_recoverable_unselected" { 8 } else { 7 };
                format!(r#"
                    async fn worker(n: int32) -> int32 {{ {check} return n; }}
                    async fn next(n: int32) -> int32 {{ return n + 10; }}
                    fn decode(r: Result<int32, int32>) -> int32 {{
                        return match (r) {{ Result.Ok(n) => n, Result.Error(e) => e }};
                    }}
                    fn convert(n: int32) -> int32 {{
                        var seed: int32 = n;
                        if (n == 7) {{
                            let first: Task<int32> = Task.Launch(worker, seed);
                            let seen = Task.JoinResult(first);
                            seed = decode(seen);
                        }}
                        let second: Task<int32> = Task.Launch(next, seed);
                        let observed = Task.JoinResult(second);
                        return decode(observed);
                    }}
                    fn main() -> int32 {{ return convert({input}); }}
                "#)
            } else if name.starts_with("helper_") {
                format!(r#"
                    async fn worker(n: int32) -> int32 {{ {check} return n; }}
                    fn convert(n: int32) -> int32 {{
                        let job: Task<int32> = Task.Launch(worker, n);
                        let observed: int32 = await job;
                        return observed;
                    }}
                    fn main() -> int32 {{ return convert(7); }}
                "#)
            } else if name.starts_with("join_") {
                let select_then = name != "join_false";
                // These caller assertions would give a different diagnostic
                // if a failed worker let either arm or the join run onward.
                let poison = if name == "join_worker_failed" { "Assert(false);" } else { "" };
                format!(r#"
                    async fn worker(n: int32) -> int32 {{ {check} return n + 1; }}
                    fn main() -> int32 {{
                        let ticket: Task<int32> = Task.Launch(worker, 7);
                        let select_then: bool = {select_then};
                        var score: int32 = 0;
                        if (select_then) {{
                            let points: int32 = await ticket;
                            {poison}
                            score = points + 10;
                        }} else {{
                            let points: int32 = await ticket;
                            {poison}
                            score = points + 20;
                        }}
                        {poison}
                        return score + 1;
                    }}
                "#)
            } else if name.starts_with("record_") {
                let poison = if name == "record_failed" { "Assert(false);" } else { "" };
                format!(r#"
                    struct Score {{ left: int32; right: int32; }}
                    async fn worker(n: int32) -> Score {{
                        {check}
                        return new Score {{ right: n + 2, left: n }};
                    }}
                    fn main() -> int32 {{
                        let request: Task<Score> = Task.Launch(worker, 7);
                        let result: Score = await request;
                        {poison}
                        return result.left + result.right;
                    }}
                "#)
            } else if name.starts_with("text_") {
                let prefix = if name == "text_over_limit" {
                    // 6 * 2^10 UTF-8 bytes at runtime, from a tiny source file.
                    let mut prefix = format!("let s0: string = \"{capture}\";");
                    for at in 0..10 {
                        prefix.push_str(&format!("let s{}: string = s{at} + s{at};", at + 1));
                    }
                    prefix + "let label: string = s10;"
                } else {
                    format!("let label: string = \"{capture}\";")
                };
                format!(r#"
                    async fn worker(label: string) -> int32 {{
                        if (label == "森林") {{ return 7; }} else {{ return 9; }}
                    }}
                    fn main() -> int32 {{
                        {prefix}
                        let job: Task<int32> = Task.Launch(worker, label);
                        let code: int32 = await job;
                        return code;
                    }}
                "#)
            } else {
                format!(r#"
                async fn worker(n: {width}) -> {result_type} {{ {check} return {returned}; }}
                fn main() -> int32 {{
                    let ticket: Task<{result_type}> = Task.Launch(worker, {capture});
                    {binding} carried: int32 = 1;
                    {tail}
                }}
            "#)
            };
            assert!(source.len() < 1024, "{name}: fixture is {} bytes", source.len());
            // CREATE_NEW prevents overwrite. Even if discovery or checking
            // panics, this exact handle deletes only the file it created.
            let mut file = OpenOptions::new().create_new(true).write(true)
                .share_mode(7).custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(&path).unwrap();
            file.write_all(source.as_bytes()).unwrap();
            file.flush().unwrap();
            let project = Project::discover(&path).unwrap();
            let lower = build_fresh_cli_source(&project, None);
            let original = if name.starts_with("join_result_") || name.starts_with("group_") || name.starts_with("serial_") || name.starts_with("helper_")
                || name.starts_with("text_") || name.starts_with("join_") || name.starts_with("record_")
            {
                assert!(lower.is_err(), "nonstock source cannot admit this checked typed owner");
                None
            } else {
                Some(lower.unwrap().into_parts().0)
            };
            let stock = build_fresh_cli_run_source(&path, None)
                .unwrap_or_else(|error| panic!("{:?}", error.into_diagnostics()));
            drop(file);
            assert!(fs::read_dir(&root).unwrap().next().is_none(), "owned fixture residue");
            let proof = original.as_ref().and_then(Plan::prove);
            assert_eq!(proof.as_ref().map(|plan| plan.shape.live_mask().count_ones() as usize).unwrap_or(0), live_count);
            if let (Some(plan), Some(original)) = (proof, original) {
                let cloned = Arc::new((*original).clone());
                let other = cloned.functions.get(&cloned.main_key().unwrap()).unwrap();
                assert!(plan.rebind(&cloned, other).is_none(), "a shared checked cache is not original Arc custody");
            }
            let _ = crate::builtins::typed_result::take_fixture_rejections();
            let witness = RouteWitness::arm();
            let (actual, offers) = crate::interp::typed_task::with_scoped_offer_witness(|| {
                Vm::<StdHost>::run_fresh_cli_run_source(stock, Vec::new(), |errors| {
                    panic!("scalar worker should retire: {errors:?}")
                })
            });
            let observed_rejections = crate::builtins::typed_result::take_fixture_rejections();
            if name == "group_both" || name.starts_with("group_depend") || name == "group_ok" {
                assert_eq!(observed_rejections, usize::from(name == "group_both"),
                    "only the authenticated authored rejection can be a retired result input");
            }
            assert_eq!(offers, match name {
                "join_result_lexical" => 3,
                "join_result_path_yes" | "join_result_path_no" | "join_result_nested_yes" => 2,
                "join_result_nested_empty" | "join_result_range_equal" | "join_result_range_reverse" => 1,
                "join_result_range" => 4,
                "join_result_range_top" | "join_result_range_hard" | "join_result_cancel_owned" => 2,
                name if name.starts_with("join_result_i64_") => 1,
                "join_result_range_budget" => 0,
                "join_result_path_hard" => 1,
                "join_result_serial_err" | "join_result_serial_ok" => 2,
                "join_result_ok" | "join_result_authored_err" | "join_result_unclassified" | "join_result_serial_hard" => 1,
                "group_four" | "group_four_failed_middle" => 4,
                "group_depend_ok" | "group_depend_second" => 3,
                "group_depend_first" => 2,
                "group_ok" | "group_first" | "group_second" | "group_both" => 2,
                "helper_recoverable_ok" | "helper_recoverable_err" => 2,
                "helper_window_independent" | "helper_window_dependent" | "helper_window_second_hard" => 2,
                "helper_window_first_hard" => 1,
                "helper_window_alternating" => 3,
                "helper_window_alternating_hard" => 2,
                "helper_window_nested_target" => 0,
                "helper_range_repeated" => 8,
                "helper_range_empty" | "helper_range_hard" => 2,
                "helper_range_budget_shared" => 18,
                "helper_mixed_root" => 3,
                "helper_mixed_root_hard" => 1,
                "helper_mixed_helper_hard" => 2,
                "helper_mixed_choice_yes" => 4,
                "helper_mixed_choice_no" => 3,
                "helper_mixed_choice_hard" => 2,
                "helper_recoverable_hard" | "helper_recoverable_unselected" => 1,
                "serial_chain" => 3,
                "serial_ok" | "serial_failed_middle" => 2,
                "serial_failed_first" | "text_same" | "text_distinct"
                | "join_true" | "join_false" | "join_worker_failed" | "record_ok" | "record_failed" => 1,
                _ => 0,
            });
            assert_eq!(witness.count(), if live_count > 0 { 1 } else { 0 }, "{name}: exact post-drop route");
            if name == "join_result_cancel_owned" {
                // The leaf is intentionally free to finish first. Neither
                // valid race can skip its retired packet or the next offer.
                assert!(matches!(&actual, Ok(2 | 3)), "unexpected cancellation: {actual:?}");
                continue;
            }
            match (actual, expected) {
                (Ok(actual), Ok(wanted)) => assert_eq!(actual, wanted),
                (Err(FreshCliFailure::Load(errors)), Err("E_TYPED_TASK_EXECUTOR"))
                    if name == "helper_window_nested_target" =>
                {
                    assert_eq!(errors.len(), 1, "nested ownership must fail before execution");
                    assert_eq!(errors[0].code.as_deref(), Some("E_TYPED_TASK_EXECUTOR"));
                }
                (Err(FreshCliFailure::Run(errors)), Err(code)) if name != "helper_window_nested_target" => {
                    assert_eq!(errors[0].code.as_deref(), Some(code));
                    assert_eq!(errors.len(), 1, "the pool should be physically joined");
                }
                (other, expected) => panic!("unexpected stock typed result: {other:?}, {expected:?}"),
            }
        }
    }
}
