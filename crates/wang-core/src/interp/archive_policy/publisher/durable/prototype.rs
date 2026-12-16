//! Private first-package arithmetic witness, not a game runner or VM API.
//! No globals, imports of executable helpers, host calls, workers, output,
//! watchers, or interpreter statement dispatch. Uses Wang's own checked
//! expression evaluator for the tiny admitted integer subset.
#![allow(dead_code)]

use super::*;
use crate::{
    ast::{BinOp, Expr, ExprKind, Stmt, UnOp},
    checker::Res,
    host::BufferHost,
    ir::{Inputs, Instruction, Integer, Statement},
    types::{IntTy, Type}, Value,
};
use std::collections::HashMap;

const MAX_WIRE: usize = 16 * 1024;
const MAX_NODES: u8 = 31;
const MAX_DEPTH: u8 = 10;

fn rejected() -> Failure {
    Failure::Vm(LoadFailure::Preflight(vec![Diagnostic::error_code(
        None, Span::default(), "E_PROTECTED_PROTOTYPE",
        "expected zero-argument Int32 Main with bounded immutable scalar arithmetic and no globals",
    )]))
}

fn only_body(project: &CheckedProject) -> Result<(usize, &[Instruction]), Failure> {
    if !project.globals.is_empty() || project.functions.len() != 1 {
        return Err(rejected());
    }
    let f = Vm::<BufferHost>::run_entry(project).map_err(|_| rejected())?;
    if f.module != project.entry || f.name != "main" || !f.params.is_empty()
        || f.ret != INT32 || f.is_extern || f.is_async
        || !f.type_params.is_empty() || !f.annotations.is_empty()
    {
        return Err(rejected());
    }
    let source = &f.body.as_ref().ok_or_else(rejected)?.stmts;
    let body = crate::ir::executable_body(project, f).map_err(|_| rejected())?.ok_or_else(rejected)?;
    let instructions = body.executable_prefix();
    if source.len() != instructions.len() || !(1..=5).contains(&instructions.len()) {
        return Err(rejected());
    }
    for (index, (stmt, instruction)) in source.iter().zip(instructions).enumerate() {
        let last = index + 1 == instructions.len();
        match (last, stmt, &instruction.op) {
            (false, Stmt::Let { name, mutable: false, ty: Some(_), init, .. },
                Statement::Bind { name: checked, init: value })
                if name == checked && init.id == value.id => {}
            (true, Stmt::Return { value: Some(source), .. }, Statement::Return(Some(result)))
                if source.id == result.id => {}
            _ => return Err(rejected()),
        }
    }
    Ok((f.module, instructions))
}

const INT32: Type = Type::Int(IntTy::I32);
const INTEGER: Integer = Integer::Signed(IntTy::I32);

#[derive(Clone, Copy)]
enum Scalar { Literal(i32), Runtime }

fn small_integer(
    project: &CheckedProject, expr: &Expr, depth: u8, nodes: &mut u8,
    locals: &BTreeSet<String>, runtime_op: &mut bool,
) -> Option<Scalar> {
    *nodes = nodes.checked_sub(1)?;
    if depth == 0 || project.types.get(expr.id as usize) != Some(&INT32) { return None; }
    match (&expr.kind, project.resolutions.get(expr.id as usize)?) {
        (ExprKind::Int(value), Res::None) => Some(Scalar::Literal(i32::try_from(*value).ok()?)),
        (ExprKind::Ident(name), Res::None) if locals.contains(name) => Some(Scalar::Runtime),
        (ExprKind::Unary { op: UnOp::Neg, expr: source }, Res::Compute { op }) => {
            if op.integer != Some(INTEGER) { return None; }
            let Inputs::Unary(UnOp::Neg, checked) = op.bind(expr).ok()? else { return None };
            if !std::ptr::eq(checked, source.as_ref()) { return None; }
            small_integer(project, checked, depth - 1, nodes, locals, runtime_op)?;
            *runtime_op = true;
            Some(Scalar::Runtime)
        }
        (ExprKind::Binary { op: source @ (BinOp::Add | BinOp::Sub | BinOp::Mul), left, right },
            Res::Compute { op }) => {
            if op.integer != Some(INTEGER) { return None; }
            // Check the approved source children even when the VM will
            // instead consume folded bits. No folded result can hide calls.
            let lhs = small_integer(project, left, depth - 1, nodes, locals, runtime_op)?;
            let rhs = small_integer(project, right, depth - 1, nodes, locals, runtime_op)?;
            match op.bind(expr).ok()? {
                Inputs::Binary(checked, a, b) if checked == *source
                    && std::ptr::eq(a, left.as_ref()) && std::ptr::eq(b, right.as_ref()) => {
                    *runtime_op = true;
                    Some(Scalar::Runtime)
                }
                Inputs::Constant(bits) => {
                    let (Scalar::Literal(a), Scalar::Literal(b)) = (lhs, rhs) else { return None };
                    let canonical = INTEGER.arithmetic(*source, i64::from(a), i64::from(b)).ok()?;
                    (bits == canonical).then_some(Scalar::Literal(i32::try_from(bits).ok()?))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

struct Proof { project: Arc<CheckedProject>, runtime_op: bool }

impl Proof {
    fn check(app: &CheckedApp) -> Result<Self, Failure> {
        let (_, instructions) = only_body(&app.program)?;
        let mut nodes = MAX_NODES;
        let mut locals = BTreeSet::new();
        let mut runtime_op = false;
        for instruction in instructions {
            let (name, expr) = match &instruction.op {
                Statement::Bind { name, init } => (Some(name), init),
                Statement::Return(Some(result)) => (None, result),
                _ => return Err(rejected()),
            };
            small_integer(&app.program, expr, MAX_DEPTH, &mut nodes, &locals, &mut runtime_op)
                .ok_or_else(rejected)?;
            if let Some(name) = name {
                if !locals.insert(name.clone()) { return Err(rejected()); }
            }
        }
        Ok(Self { project: Arc::clone(&app.program), runtime_op })
    }
}

fn evaluate(vm: &mut Vm<BufferHost>, proof: &Proof) -> Result<i32, Failure> {
    let (module, instructions) = only_body(&proof.project)?;
    let mut scopes = vec![HashMap::new()];
    for instruction in instructions {
        let (name, expression) = match &instruction.op {
            Statement::Bind { name, init } => (Some(name), init),
            Statement::Return(Some(result)) => (None, result),
            _ => return Err(rejected()),
        };
        let value = vm.eval(module, &mut scopes, expression)
            .map_err(|error| Failure::Vm(LoadFailure::Initialization(vec![error.diagnostic(&proof.project)])))?;
        let Value::Int(result) = value else { return Err(rejected()) };
        let signed = i32::try_from(result).map_err(|_| rejected())?;
        if let Some(name) = name {
            scopes[0].insert(name.clone(), Value::Int(i64::from(signed)));
        } else {
            return Ok(signed);
        }
    }
    Err(rejected())
}

pub(super) struct Prototype<'config, F: OwnerFence> {
    owner: DurableIdle<'config, BufferHost, F>,
    proof: Proof,
}

impl<'config, F: OwnerFence> Prototype<'config, F> {
    /// Private first-package witness only. This does not install or launch
    /// any public App; enrolled reopen remains the normal idle SDK route.
    pub(super) fn prepare_fresh(
        protection: Protection<'config>,
        mut fence: F,
        wire: &[u8],
        expected_wire_sha256: [u8; 32],
    ) -> Result<Self, Failure> {
        if wire.len() > MAX_WIRE { return Err(rejected()); }
        let mut lease = fence.begin().map_err(|_| Failure::Unavailable)?;
        let (vm, active, proof) = DurableIdle::<'config, BufferHost, F>::start_proved_under(
            BufferHost::new(), &protection, &mut lease,
            TrustedStart::Fresh { wire, expected_wire_sha256 }, Proof::check,
        )?;
        drop(lease);
        Ok(Self { owner: DurableIdle { vm, protection, active, fence }, proof })
    }

    #[cfg(test)]
    pub(super) fn has_runtime_arithmetic(&self) -> bool { self.proof.runtime_op }

    /// Consume the only owner. No transaction, host callback, or entry-frame
    /// dispatch runs during evaluation. Keep the sole-owner fence until the
    /// VM and its checked proof are torn down on success or failure.
    pub(super) fn run_once(self) -> Result<i32, Failure> {
        let Self { owner: DurableIdle { mut vm, active, fence, protection }, proof } = self;
        let result = (|| {
            if vm.activation_quarantined() || vm.scheduler.is_some()
                || vm.installed_archive_image != Some(active.inner())
                || vm.protected_sequence != Some(active.sequence())
                || !vm.project().is_some_and(|project| Arc::ptr_eq(project, &proof.project))
            {
                return Err(Failure::Unavailable);
            }
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| evaluate(&mut vm, &proof)))
                .map_err(|_| Failure::Unavailable)?
        })();
        drop(vm);
        drop(proof);
        drop(protection);
        drop(fence);
        result
    }
}
