//! Bounded checked regions for one stock non-adjacent scalar await. This frame
//! cannot retain Wang locals, a VM, a callable value or an unchecked stack.

use super::*;
use super::super::{PublicationEffect, TraceFrame};
use crate::ast::{BinOp, Expr, ExprId, ExprKind, Stmt};
use crate::builtins::typed_result::{CompletionSubscription, RootThread};
use crate::checker::Res;
use crate::ir::{executable_body, CheckedTypedHandoff, Code, Instruction, Integer, Statement};
use crate::scheduler::OwnedScheduler;
use crate::types::{IntTy, Type};
use std::sync::Weak;

const I32: Type = Type::Int(IntTy::I32);
const ARITHMETIC: Integer = Integer::Signed(IntTy::I32);

#[cfg(test)]
thread_local! {
    static DETACHED_ROUTE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

const MAX_SLOTS: usize = 12;
const MAX_NODES: usize = 96;
const MAX_DEPTH: usize = 8;

type Slot = usize;
type Locals<'p> = Vec<(&'p str, Slot)>;

#[derive(PartialEq, Eq)]
struct Shape {
    launch_site: ExprId,
    await_pc: usize,
    await_site: ExprId,
    resume_pc: usize,
    result: Slot,
    prefix: Vec<Binding>,
    live: u16,
    suffix: Region,
}

#[derive(PartialEq, Eq)]
struct Scalar {
    site: ExprId,
    kind: ScalarOp,
}

#[derive(PartialEq, Eq)]
enum ScalarOp {
    Literal(i32),
    Read(Slot),
    Arithmetic(BinOp, Box<Scalar>, Box<Scalar>),
}

impl Scalar {
    fn eval(&self, slots: &Slots) -> Option<i32> {
        match &self.kind {
            ScalarOp::Literal(bits) => Some(*bits),
            ScalarOp::Read(slot) => slots.0[*slot],
            ScalarOp::Arithmetic(op, left, right) => {
                ARITHMETIC.arithmetic(*op, i64::from(left.eval(slots)?), i64::from(right.eval(slots)?))
                    .ok().and_then(|bits| i32::try_from(bits).ok())
            }
        }
    }
}

#[derive(PartialEq, Eq)]
enum Condition {
    Literal(ExprId, bool),
    Compare(ExprId, BinOp, Scalar, Scalar),
}

impl Condition {
    fn eval(&self, slots: &Slots) -> Option<bool> {
        match self {
            Self::Literal(_, value) => Some(*value),
            Self::Compare(_, op, left, right) => {
                let (left, right) = (left.eval(slots)?, right.eval(slots)?);
                Some(match op {
                    BinOp::Eq => left == right, BinOp::Ne => left != right,
                    BinOp::Lt => left < right, BinOp::Le => left <= right,
                    BinOp::Gt => left > right, BinOp::Ge => left >= right,
                    _ => return None,
                })
            }
        }
    }
}

#[derive(PartialEq, Eq)]
struct Binding {
    pc: usize,
    slot: Slot,
    init: Scalar,
}

#[derive(PartialEq, Eq)]
struct Region {
    binds: Vec<Binding>,
    terminal_pc: usize,
    terminal: Exit,
}

#[derive(PartialEq, Eq)]
enum Exit {
    Return(Scalar),
    Branch { condition: Condition, yes: Box<Region>, no: Box<Region> },
}

struct Slots([Option<i32>; MAX_SLOTS]);

impl Slots {
    fn put(&mut self, slot: Slot, value: i32) -> Option<()> {
        let target = self.0.get_mut(slot)?;
        if target.is_some() { return None; }
        *target = Some(value);
        Some(())
    }

    fn execute_bindings(&mut self, builds: &[Binding]) -> Option<()> {
        for build in builds {
            let value = build.init.eval(self)?;
            self.put(build.slot, value)?;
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

impl Region {
    fn run(&self, slots: &mut Slots) -> Option<i32> {
        slots.execute_bindings(&self.binds)?;
        match &self.terminal {
            Exit::Return(value) => value.eval(slots),
            Exit::Branch { condition, yes, no } => {
                if condition.eval(slots)? { yes.run(slots) } else { no.run(slots) }
            }
        }
    }
}

pub(super) struct Plan {
    original: Weak<CheckedProject>,
    shape: Shape,
}

struct Proof<'p> {
    handoff: CheckedTypedHandoff<'p>,
    shape: Shape,
    capture: i32,
    launch: &'p Expr,
    wait: &'p Expr,
}

struct Verifier<'p> {
    project: &'p CheckedProject,
    ticket: &'p str,
    nodes: Vec<ExprId>,
    next_slot: Slot,
    reads: u16,
}

impl<'p> Verifier<'p> {
    fn touch(&mut self, expr: &Expr, ty: &Type, depth: usize) -> Option<()> {
        if self.nodes.len() == MAX_NODES || depth == 0 || self.nodes.contains(&expr.id)
            || self.project.types.get(expr.id as usize) != Some(ty)
        {
            return None;
        }
        self.nodes.push(expr.id);
        Some(())
    }

    fn name(&mut self, locals: &mut Locals<'p>, name: &'p str) -> Option<Slot> {
        if self.next_slot == MAX_SLOTS || name == self.ticket || locals.iter().any(|(used, _)| *used == name) {
            return None;
        }
        let slot = self.next_slot;
        self.next_slot += 1;
        locals.push((name, slot));
        Some(slot)
    }

    fn scalar(&mut self, expr: &Expr, locals: &Locals<'_>, depth: usize) -> Option<Scalar> {
        self.touch(expr, &I32, depth)?;
        let kind = match (&expr.kind, self.project.resolutions.get(expr.id as usize)?) {
            (ExprKind::Int(bits), Res::None) => ScalarOp::Literal(i32::try_from(*bits).ok()?),
            (ExprKind::Ident(name), Res::None) => {
                let slot = locals.iter().find(|(local, _)| *local == name.as_str())?.1;
                self.reads |= 1 << slot;
                ScalarOp::Read(slot)
            }
            (ExprKind::Binary { op: operator, left, right }, Res::Compute { op })
                if matches!(operator, BinOp::Add | BinOp::Sub | BinOp::Mul)
                    && op.code == Code::Binary(*operator) && op.integer == Some(ARITHMETIC) =>
            {
                ScalarOp::Arithmetic(*operator, Box::new(self.scalar(left, locals, depth - 1)?),
                    Box::new(self.scalar(right, locals, depth - 1)?))
            }
            _ => return None,
        };
        Some(Scalar { site: expr.id, kind })
    }

    fn condition(&mut self, expr: &Expr, locals: &Locals<'_>) -> Option<Condition> {
        self.touch(expr, &Type::Bool, MAX_DEPTH)?;
        match (&expr.kind, self.project.resolutions.get(expr.id as usize)?) {
            (ExprKind::Bool(value), Res::None) => Some(Condition::Literal(expr.id, *value)),
            (ExprKind::Binary { op: operator, left, right }, Res::Compute { op })
                if matches!(operator, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
                    && op.code == Code::Binary(*operator) && op.integer.is_none() =>
            {
                Some(Condition::Compare(expr.id, *operator,
                    self.scalar(left, locals, MAX_DEPTH - 1)?,
                    self.scalar(right, locals, MAX_DEPTH - 1)?))
            }
            _ => None,
        }
    }

    fn bind(
        &mut self, raw: &'p Stmt, lowered: &Statement, locals: &mut Locals<'p>, pc: usize,
    ) -> Option<Binding> {
        let Stmt::Let { name, init, mutable: false, .. } = raw else { return None };
        let Statement::Bind { name: lowered_name, init: lowered_init } = lowered else { return None };
        if name != lowered_name || init.id != lowered_init.id { return None; }
        let init = self.scalar(lowered_init, locals, MAX_DEPTH)?;
        let slot = self.name(locals, name)?;
        Some(Binding { pc, slot, init })
    }

    fn region(
        &mut self, raw: &'p [Stmt], lowered: &[Instruction], mut locals: Locals<'p>,
        start_pc: usize, depth: usize,
    ) -> Option<Region> {
        if depth == 0 || raw.len() != lowered.len() || raw.len() > MAX_SLOTS + 1 {
            return None;
        }
        let (last, prefix) = raw.split_last()?;
        let (last_ir, prefix_ir) = lowered.split_last()?;
        let mut binds = Vec::new();
        for (offset, (source, checked)) in prefix.iter().zip(prefix_ir).enumerate() {
            binds.push(self.bind(source, &checked.op, &mut locals, start_pc + offset)?);
        }
        let terminal = match (last, &last_ir.op) {
            (Stmt::Return { value: Some(value), .. }, Statement::Return(Some(checked))) if value.id == checked.id => {
                Exit::Return(self.scalar(checked, &locals, MAX_DEPTH)?)
            }
            (Stmt::If { cond, then_block, else_block: Some(else_block), .. },
             Statement::Branch { condition, if_true, if_false: Some(if_false) }) if cond.id == condition.id => {
                // Each arm returns. Its lexical bindings cannot leak across
                // the other arm, and no synthetic join PC is inferred.
                let condition = self.condition(condition, &locals)?;
                let yes = self.region(&then_block.stmts, &if_true.instructions, locals.clone(), 0, depth - 1)?;
                let no = self.region(&else_block.stmts, &if_false.instructions, locals, 0, depth - 1)?;
                Exit::Branch { condition, yes: Box::new(yes), no: Box::new(no) }
            }
            _ => return None,
        };
        Some(Region { binds, terminal_pc: start_pc + prefix.len(), terminal })
    }
}

fn prove_body<'p>(project: &'p CheckedProject, entry: &'p FnDef) -> Option<Proof<'p>> {
    if entry.ret != I32 || !entry.params.is_empty() || !entry.annotations.is_empty()
        || !project.globals.is_empty()
    {
        return None;
    }
    let body = executable_body(project, entry).ok()??;
    let raw = entry.body.as_ref()?.stmts.as_slice();
    let lowered = body.instructions.as_ref();
    if raw.len() != lowered.len() || raw.len() > MAX_SLOTS + 2 { return None; }
    let Statement::Bind { name: ticket, init: launch } = &lowered.first()?.op else { return None };
    let Stmt::Let { name, init, mutable: false, .. } = raw.first()? else { return None };
    if name != ticket || init.id != launch.id { return None; }
    let (await_pc, (result_name, wait)) = lowered.iter().enumerate().find_map(|(pc, instruction)| {
        let Statement::Bind { name, init } = &instruction.op else { return None };
        project.typed_task_await(init).map(|_| (pc, (name, init)))
    })?;
    if await_pc < 2 || await_pc + 1 >= lowered.len() { return None; }
    let Stmt::Let { name, init, mutable: false, .. } = &raw[await_pc] else { return None };
    if name != result_name || init.id != wait.id || name == ticket { return None; }

    let handoff = CheckedTypedHandoff::checked(project, entry, launch, wait)?;
    if !handoff.matches_generation(project)
        || !crate::ir::typed_task_leaf(project, handoff.worker(), handoff.launch().result)
        || handoff.capture_layout().bytes != 4 || handoff.capture_layout().alignment != 4
        || handoff.result_layout().bytes != 4 || handoff.result_layout().alignment != 4
    {
        return None;
    }
    let captured = handoff.capture();
    let ExprKind::Int(bits) = &captured.kind else { return None };
    if !matches!(project.resolutions.get(captured.id as usize), Some(Res::None)) { return None; }
    let capture = i32::try_from(*bits).ok()?;

    let mut verifier = Verifier {
        project, ticket: ticket.as_str(), nodes: vec![launch.id, captured.id, wait.id, handoff.wait().task_use],
        next_slot: 0, reads: 0,
    };
    let mut locals = Vec::new();
    let mut prefix = Vec::new();
    for pc in 1..await_pc {
        let binding = verifier.bind(&raw[pc], &lowered[pc].op, &mut locals, pc)?;
        prefix.push(binding);
    }
    let result = verifier.name(&mut locals, result_name)?;
    verifier.reads = 0;
    let resume_pc = await_pc + 1;
    let suffix = verifier.region(&raw[resume_pc..], &lowered[resume_pc..], locals, resume_pc, MAX_DEPTH)?;
    let result_bit = 1_u16 << result;
    let live = verifier.reads & (result_bit - 1);
    if live == 0 || verifier.reads & result_bit == 0 { return None; }
    let shape = Shape { launch_site: launch.id, await_pc, await_site: wait.id, resume_pc,
        result, prefix, live, suffix };
    Some(Proof { handoff, shape, capture, launch, wait })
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
    live: Slots,
    result: CompletionSubscription,
}

impl Frame {
    fn wait_resume(self, active: &Arc<CheckedProject>, entry: &FnDef) -> Result<i32, RuntimeError> {
        let Frame { program, plan, mut live, result } = self;
        let state = || failure(entry, entry.span, "E_TYPED_TASK_STATE");
        if !Arc::ptr_eq(&program, active) || live.mask() != plan.shape.live {
            return Err(state());
        }
        let wait_span = plan.rebind(active, entry).ok_or_else(state)?.wait.span;
        // No VM call frame, only the exact live scalar slots. The stock
        // process root, not a scheduler worker, synchronously waits.
        let observed = result.wait_on_root(ROOT_ERROR_GRACE)
            .map_err(|code| failure(entry, wait_span, code))?;
        let proof = plan.rebind(active, entry).ok_or_else(state)?;
        live.put(proof.shape.result, observed).ok_or_else(state)?;
        proof.shape.suffix.run(&mut live).ok_or_else(state)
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
    // All prefix operations are pure, bounded and total. Stage them before
    // admission; no discarded branch or released VM has an observable effect.
    let mut live = Slots([None; MAX_SLOTS]);
    live.execute_bindings(&proof.shape.prefix)
        .ok_or_else(|| diagnose(failure(entry, proof.launch.span, "E_TYPED_TASK_STATE")))?;
    live.retain(proof.shape.live);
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
        for (name, binding, check, tail, live_count, expected) in [
            ("wrap", "let", "", sum, 1, Ok(i32::MIN)),
            ("ordinary", "var", "", sum, 0, Ok(i32::MIN)),
            ("failed", "let", "Assert(false);", sum, 1, Err("E_TYPED_TASK_FAILED")),
            ("branched", "let", "", branched, 2, Ok(i32::MAX - 1)),
        ] {
            let path = root.join(format!("{name}.wang"));
            let source = format!(r#"
                async fn worker(n: int32) -> int32 {{ {check} return n; }}
                fn main() -> int32 {{
                    let ticket: Task<int32> = Task.Launch(worker, 2147483647);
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
            assert_eq!(proof.as_ref().map(|plan| plan.shape.live.count_ones()).unwrap_or(0), live_count);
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
