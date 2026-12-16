//! Immutable proof of a bounded checked region around one typed Int32 await.
//! This describes code and storage only. A caller still needs its original
//! Build/executor authority, actual frame ownership and terminal subscription.

use crate::{
    ast::{BinOp, Expr, ExprId, ExprKind, Stmt},
    checker::{CheckedProject, FnDef, Res},
    types::{IntTy, Type},
    Span,
};
use super::{TypedTaskCapture, executable_body, CheckedTypedHandoff, Code, Instruction, Integer, Statement};

const I32: Type = Type::Int(IntTy::I32);
const ARITHMETIC: Integer = Integer::Signed(IntTy::I32);
const MAX_SLOTS: usize = 12;
const MAX_NODES: usize = 96;
const MAX_DEPTH: usize = 8;

type Slot = usize;
type Locals<'p> = Vec<(&'p str, Slot)>;

#[derive(PartialEq, Eq)]
pub struct CheckedScalarShape {
    launch_site: ExprId,
    await_pc: usize,
    await_site: ExprId,
    resume_pc: usize,
    result: Slot,
    prefix: Vec<ScalarContinuationBinding>,
    live: u16,
    suffix: ScalarContinuationRegion,
}

#[derive(PartialEq, Eq)]
pub struct ScalarContinuationExpr {
    site: ExprId,
    span: Span,
    kind: ScalarContinuationOp,
}

#[derive(PartialEq, Eq)]
pub enum ScalarContinuationOp {
    Literal(i32),
    Read(Slot),
    Arithmetic(BinOp, Box<ScalarContinuationExpr>, Box<ScalarContinuationExpr>),
}

#[derive(PartialEq, Eq)]
pub enum ScalarContinuationCondition {
    Literal(ExprId, bool),
    Compare(ExprId, BinOp, ScalarContinuationExpr, ScalarContinuationExpr),
}

#[derive(PartialEq, Eq)]
pub struct ScalarContinuationBinding {
    pc: usize,
    slot: Slot,
    init: ScalarContinuationExpr,
}

#[derive(PartialEq, Eq)]
pub struct ScalarContinuationRegion {
    binds: Vec<ScalarContinuationBinding>,
    terminal_pc: usize,
    terminal_span: Span,
    terminal: ScalarContinuationExit,
}

#[derive(PartialEq, Eq)]
pub enum ScalarContinuationExit {
    Return(ScalarContinuationExpr),
    Branch { condition: ScalarContinuationCondition, yes: Box<ScalarContinuationRegion>, no: Box<ScalarContinuationRegion> },
}

pub struct CheckedScalarContinuation<'p> {
    handoff: CheckedTypedHandoff<'p>,
    shape: CheckedScalarShape,
    capture: TypedTaskCapture,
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

    fn scalar(&mut self, expr: &Expr, locals: &Locals<'_>, depth: usize) -> Option<ScalarContinuationExpr> {
        self.touch(expr, &I32, depth)?;
        let kind = match (&expr.kind, self.project.resolutions.get(expr.id as usize)?) {
            (ExprKind::Int(bits), Res::None) => ScalarContinuationOp::Literal(i32::try_from(*bits).ok()?),
            (ExprKind::Ident(name), Res::None) => {
                let slot = locals.iter().find(|(local, _)| *local == name.as_str())?.1;
                self.reads |= 1 << slot;
                ScalarContinuationOp::Read(slot)
            }
            (ExprKind::Binary { op: operator, left, right }, Res::Compute { op })
                if matches!(operator, BinOp::Add | BinOp::Sub | BinOp::Mul)
                    && op.code == Code::Binary(*operator) && op.integer == Some(ARITHMETIC) =>
            {
                ScalarContinuationOp::Arithmetic(*operator, Box::new(self.scalar(left, locals, depth - 1)?),
                    Box::new(self.scalar(right, locals, depth - 1)?))
            }
            _ => return None,
        };
        Some(ScalarContinuationExpr { site: expr.id, span: expr.span, kind })
    }

    fn condition(&mut self, expr: &Expr, locals: &Locals<'_>) -> Option<ScalarContinuationCondition> {
        self.touch(expr, &Type::Bool, MAX_DEPTH)?;
        match (&expr.kind, self.project.resolutions.get(expr.id as usize)?) {
            (ExprKind::Bool(value), Res::None) => Some(ScalarContinuationCondition::Literal(expr.id, *value)),
            (ExprKind::Binary { op: operator, left, right }, Res::Compute { op })
                if matches!(operator, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
                    && op.code == Code::Binary(*operator) && op.integer.is_none() =>
            {
                Some(ScalarContinuationCondition::Compare(expr.id, *operator,
                    self.scalar(left, locals, MAX_DEPTH - 1)?,
                    self.scalar(right, locals, MAX_DEPTH - 1)?))
            }
            _ => None,
        }
    }

    fn bind(
        &mut self, raw: &'p Stmt, lowered: &Statement, locals: &mut Locals<'p>, pc: usize,
    ) -> Option<ScalarContinuationBinding> {
        let Stmt::Let { name, init, mutable: false, .. } = raw else { return None };
        let Statement::Bind { name: lowered_name, init: lowered_init } = lowered else { return None };
        if name != lowered_name || init.id != lowered_init.id { return None; }
        let init = self.scalar(lowered_init, locals, MAX_DEPTH)?;
        let slot = self.name(locals, name)?;
        Some(ScalarContinuationBinding { pc, slot, init })
    }

    fn region(
        &mut self, raw: &'p [Stmt], lowered: &[Instruction], mut locals: Locals<'p>,
        start_pc: usize, depth: usize,
    ) -> Option<ScalarContinuationRegion> {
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
                ScalarContinuationExit::Return(self.scalar(checked, &locals, MAX_DEPTH)?)
            }
            (Stmt::If { cond, then_block, else_block: Some(else_block), .. },
             Statement::Branch { condition, if_true, if_false: Some(if_false) }) if cond.id == condition.id => {
                // Each arm returns. Its lexical bindings cannot leak across
                // the other arm, and no synthetic join PC is inferred.
                let condition = self.condition(condition, &locals)?;
                let yes = self.region(&then_block.stmts, &if_true.instructions, locals.clone(), 0, depth - 1)?;
                let no = self.region(&else_block.stmts, &if_false.instructions, locals, 0, depth - 1)?;
                ScalarContinuationExit::Branch { condition, yes: Box::new(yes), no: Box::new(no) }
            }
            _ => return None,
        };
        Some(ScalarContinuationRegion { binds, terminal_pc: start_pc + prefix.len(), terminal_span: last_ir.span, terminal })
    }
}

struct PrefixProof<'p> {
    handoff: CheckedTypedHandoff<'p>,
    capture: TypedTaskCapture,
    launch: &'p Expr,
    wait: &'p Expr,
    await_pc: usize,
    resume_pc: usize,
    result: Slot,
    result_name: &'p str,
    prefix: Vec<ScalarContinuationBinding>,
    scope: Locals<'p>,
    verifier: Verifier<'p>,
    raw: &'p [Stmt],
    lowered: &'p [Instruction],
}

fn prove_prefix<'p>(project: &'p CheckedProject, entry: &'p FnDef, width: u8) -> Option<PrefixProof<'p>> {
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

        || handoff.result_layout().bytes != width || handoff.result_layout().alignment != width
    {
        return None;
    }
    let captured = handoff.capture();
    let ExprKind::Int(bits) = &captured.kind else { return None };
    if !matches!(project.resolutions.get(captured.id as usize), Some(Res::None)) { return None; }
    let capture = TypedTaskCapture::checked(handoff.launch().result, *bits)?;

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
    Some(PrefixProof { handoff, capture, launch, wait, await_pc, resume_pc, result,
        result_name, prefix, scope: locals, verifier, raw: &raw[resume_pc..], lowered: &lowered[resume_pc..] })
}

fn prove<'p>(project: &'p CheckedProject, entry: &'p FnDef) -> Option<CheckedScalarContinuation<'p>> {
    let PrefixProof { handoff, capture, launch, wait, await_pc, resume_pc, result, prefix,
        scope, mut verifier, raw, lowered, .. } = prove_prefix(project, entry, 4)?;
    let suffix = verifier.region(raw, lowered, scope, resume_pc, MAX_DEPTH)?;
    let result_bit = 1_u16 << result;
    let live = verifier.reads & (result_bit - 1);
    if live == 0 || verifier.reads & result_bit == 0 { return None; }
    let shape = CheckedScalarShape { launch_site: launch.id, await_pc, await_site: wait.id, resume_pc,
        result, prefix, live, suffix };
    Some(CheckedScalarContinuation { handoff, shape, capture, launch, wait })
}

// Stock-only typed equality terminal. It uses the same checked I32
// prefix/arm verifier as the native descriptor, but does not widen that
// descriptor's expression/terminal enums or pretend I64 is an I32 spill.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) mod stock_wide {
    use super::*;

    #[derive(PartialEq, Eq)]
    pub(crate) struct Shape {
        result_slot: Slot,
        result_site: ExprId,
        guard_site: ExprId,
        literal_site: ExprId,
        literal: i64,
        await_pc: usize,
        resume_pc: usize,
        prefix: Vec<ScalarContinuationBinding>,
        live: u16,
        yes: ScalarContinuationRegion,
        no: ScalarContinuationRegion,
    }

    impl Shape {
        pub(crate) fn prefix(&self) -> &[ScalarContinuationBinding] { &self.prefix }
        pub(crate) fn live_mask(&self) -> u16 { self.live }
        pub(crate) fn select(&self, result: i64) -> &ScalarContinuationRegion {
            if result == self.literal { &self.yes } else { &self.no }
        }
    }

    pub(crate) struct Proof<'p> {
        pub(crate) handoff: CheckedTypedHandoff<'p>,
        pub(crate) capture: TypedTaskCapture,
        pub(crate) launch: &'p Expr,
        pub(crate) wait: &'p Expr,
        pub(crate) shape: Shape,
    }

    pub(crate) fn checked<'p>(project: &'p CheckedProject, entry: &'p FnDef) -> Option<Proof<'p>> {
        let PrefixProof { handoff, capture, launch, wait, await_pc, resume_pc, result, result_name,
            prefix, scope, mut verifier, raw, lowered } = prove_prefix(project, entry, 8)?;
        let [Stmt::If { cond, then_block, else_block: Some(other), .. }] = raw else { return None; };
        let [branch] = lowered else { return None; };
        let Statement::Branch { condition, if_true, if_false: Some(if_false) } = &branch.op
            else { return None; };
        if cond.id != condition.id { return None; }
        verifier.touch(condition, &Type::Bool, MAX_DEPTH)?;
        let (ExprKind::Binary { op: BinOp::Eq, left, right }, Some(Res::Compute { op })) =
            (&condition.kind, project.resolutions.get(condition.id as usize)) else { return None; };
        if op.code != Code::Binary(BinOp::Eq) || op.integer.is_some() { return None; }
        let wide = Type::Int(IntTy::I64);
        for expr in [left.as_ref(), right.as_ref()] {
            verifier.touch(expr, &wide, MAX_DEPTH - 1)?;
            if !matches!(project.resolutions.get(expr.id as usize), Some(Res::None)) { return None; }
        }
        if !matches!(&left.kind, ExprKind::Ident(name) if name == result_name) { return None; }
        let ExprKind::Int(literal) = &right.kind else { return None; };
        let yes = verifier.region(&then_block.stmts, &if_true.instructions, scope.clone(), 0, MAX_DEPTH - 1)?;
        let no = verifier.region(&other.stmts, &if_false.instructions, scope, 0, MAX_DEPTH - 1)?;
        let result_bit = 1_u16 << result;
        let live = verifier.reads & (result_bit - 1);
        // The I64 result has a dedicated, previously empty result slot;
        // neither returning I32 arm may read it as an I32 local.
        if live == 0 || verifier.reads & result_bit != 0 { return None; }
        let shape = Shape { result_slot: result, result_site: left.id, guard_site: condition.id, literal_site: right.id,
            literal: *literal, await_pc, resume_pc, prefix, live, yes, no };
        Some(Proof { handoff, capture, launch, wait, shape })
    }
}

impl<'p> CheckedScalarContinuation<'p> {
    /// Verify immutable code in the exact checked main. Not an executor grant:
    /// it neither admits a source/archive origin nor creates a frame or ticket.
    pub fn checked(project: &'p CheckedProject, entry: &'p FnDef) -> Option<Self> {
        prove(project, entry)
    }

    pub fn handoff(&self) -> &CheckedTypedHandoff<'p> { &self.handoff }
    pub fn launch_expr(&self) -> &'p Expr { self.launch }
    pub fn await_expr(&self) -> &'p Expr { self.wait }
    pub fn capture(&self) -> TypedTaskCapture { self.capture }
    pub fn shape(&self) -> &CheckedScalarShape { &self.shape }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn into_shape(self) -> CheckedScalarShape { self.shape }
}

impl CheckedScalarShape {
    pub const SLOT_CAPACITY: usize = MAX_SLOTS;

    pub fn launch_site(&self) -> ExprId { self.launch_site }
    pub fn await_pc(&self) -> usize { self.await_pc }
    pub fn await_site(&self) -> ExprId { self.await_site }
    pub fn resume_pc(&self) -> usize { self.resume_pc }
    pub fn result_slot(&self) -> usize { self.result }
    pub fn prefix(&self) -> &[ScalarContinuationBinding] { &self.prefix }
    pub fn live_slots(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.result).filter(|&slot| self.live & (1 << slot) != 0)
    }
    pub fn suffix(&self) -> &ScalarContinuationRegion { &self.suffix }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn live_mask(&self) -> u16 { self.live }
}

impl ScalarContinuationBinding {
    pub fn pc(&self) -> usize { self.pc }
    pub fn slot(&self) -> usize { self.slot }
    pub fn init(&self) -> &ScalarContinuationExpr { &self.init }
}

impl ScalarContinuationExpr {
    pub fn site(&self) -> ExprId { self.site }
    pub fn span(&self) -> Span { self.span }
    pub fn operation(&self) -> &ScalarContinuationOp { &self.kind }
}

impl ScalarContinuationRegion {
    pub fn bindings(&self) -> &[ScalarContinuationBinding] { &self.binds }
    pub fn terminal_pc(&self) -> usize { self.terminal_pc }
    pub fn terminal_span(&self) -> Span { self.terminal_span }
    pub fn terminal(&self) -> &ScalarContinuationExit { &self.terminal }
}
