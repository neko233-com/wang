//! Checked typed task routes. No representation in the legacy status call ABI.
use crate::{
    ast::{BinOp, Expr, ExprId, ExprKind, UnOp},
    checker::{CheckedProject, FnDef, Res},
    types::{IntTy, Type},
};
use super::{executable_body, Call, CallTarget, Code, Integer, Statement};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TypedTaskKind { Int32 }

impl TypedTaskKind {
    pub fn value_type(self) -> Type { Type::Int(IntTy::I32) }
    pub fn task_type(self) -> Type { Type::TaskResult(Box::new(self.value_type())) }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedTypedLaunch {
    pub site: ExprId,
    pub owner_entry: String,
    pub worker: String,
    pub capture: ExprId,
    pub result: TypedTaskKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedTypedAwait {
    pub site: ExprId,
    pub owner_entry: String,
    pub launch: ExprId,
    pub task_use: ExprId,
    pub result: TypedTaskKind,
}

pub(crate) fn launch_operands(expr: &Expr) -> Option<(&Expr, &Expr)> {
    let ExprKind::Call { callee, args } = &expr.kind else { return None };
    let ExprKind::Field { base, name } = &callee.kind else { return None };
    let [worker, capture] = args.as_slice() else { return None };
    (name == "Launch" && matches!(&base.kind, ExprKind::Ident(ns) if ns == "Task"))
        .then_some((worker, capture))
}

impl CheckedTypedLaunch {
    pub(crate) fn binds(&self, project: &CheckedProject, expr: &Expr) -> bool {
        let Some((target, capture)) = launch_operands(expr) else { return false };
        self.site == expr.id && self.capture == capture.id
            && project.types.get(expr.id as usize) == Some(&self.result.task_type())
            && project.types.get(capture.id as usize) == Some(&self.result.value_type())
            && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
            && matches!((&target.kind, project.resolutions.get(target.id as usize)),
                (ExprKind::Ident(written), Some(Res::FnRef { module, name }))
                    if written == name && self.worker == format!("m{module}::{name}"))
    }
}

impl CheckedTypedAwait {
    pub(crate) fn binds(&self, project: &CheckedProject, expr: &Expr) -> bool {
        let ExprKind::Await(task) = &expr.kind else { return false };
        self.site == expr.id && self.task_use == task.id
            && matches!(&task.kind, ExprKind::Ident(_))
            && project.types.get(expr.id as usize) == Some(&self.result.value_type())
            && project.types.get(task.id as usize) == Some(&self.result.task_type())
            && matches!(project.resolutions.get(task.id as usize), Some(Res::None))
    }
}

pub(crate) fn signature(worker: &FnDef, kind: TypedTaskKind) -> bool {
    let ty = kind.value_type();
    matches!(worker.params.as_slice(), [(_, arg)] if arg == &ty) && worker.ret == ty
        && worker.is_async && !worker.is_extern && worker.type_params.is_empty()
        && worker.generic_instance.is_none() && !worker.is_specialization_template()
        && worker.mutable_params.is_empty() && worker.take_params.is_empty()
        && worker.annotations.is_empty() && worker.key == format!("m{}::{}", worker.module, worker.name)
}

// VM canonicalizes after each operation, while the existing native scalar
// path carries i64 arithmetic and checks the int32 result at the FS ABI.
// Prove *every* intermediate fits on all int32 inputs, so neither path needs
// a width correction. Interval overapproximation can conservatively refuse.
type Bounds = (i64, i64);
const I32_BOUNDS: Bounds = (i32::MIN as i64, i32::MAX as i64);
const LEAF_EXPR_DEPTH: u8 = 8;
const LEAF_EXPR_NODES: u8 = 31;

fn bounded_int32(
    project: &CheckedProject, expr: &Expr, parameter: &str, depth: u8, nodes: &mut u8,
) -> Option<Bounds> {
    if depth == 0 || *nodes == 0 { return None; }
    *nodes -= 1;
    let nominal = Type::Int(IntTy::I32);
    if project.types.get(expr.id as usize) != Some(&nominal) { return None; }
    let res = project.resolutions.get(expr.id as usize)?;
    let bounds = match (&expr.kind, res) {
        (ExprKind::Ident(name), Res::None) if name == parameter => I32_BOUNDS,
        (ExprKind::Int(n), Res::None) => (*n, *n),
        (ExprKind::Unary { op: UnOp::Neg, expr: inner }, Res::Compute { op }) => {
            if op.code != Code::Unary(UnOp::Neg) { return None; }
            if let (ExprKind::Int(magnitude), None) = (&inner.kind, op.integer) {
                // The checker models a negative token pair as one signed
                // literal. Its synthetic positive magnitude is never an
                // admitted wider expression, but is required for MIN.
                if depth <= 1 || *nodes == 0
                    || project.types.get(inner.id as usize) != Some(&Type::Int(IntTy::I64))
                    || !matches!(project.resolutions.get(inner.id as usize), Some(Res::None))
                    || *magnitude < 0
                {
                    return None;
                }
                *nodes -= 1;
                let signed = magnitude.checked_neg()?;
                (signed, signed)
            } else {
                if op.integer != Some(Integer::Signed(IntTy::I32)) { return None; }
                let (min, max) = bounded_int32(project, inner, parameter, depth - 1, nodes)?;
                (-max, -min)
            }
        }
        (ExprKind::Binary { op: binary, left, right }, Res::Compute { op }) => {
            if !matches!(binary, BinOp::Add | BinOp::Sub | BinOp::Mul)
                || op.integer != Some(Integer::Signed(IntTy::I32))
            {
                return None;
            }
            let (a, b) = bounded_int32(project, left, parameter, depth - 1, nodes)?;
            let (c, d) = bounded_int32(project, right, parameter, depth - 1, nodes)?;
            // Bounds already fit i32 so all endpoint products fit i64.
            let span = match binary {
                BinOp::Add => (a + c, b + d),
                BinOp::Sub => (a - d, b - c),
                BinOp::Mul => {
                    let products = [a * c, a * d, b * c, b * d];
                    (*products.iter().min()?, *products.iter().max()?)
                }
                _ => return None,
            };
            match op.code {
                Code::Binary(checked) if checked == *binary => span,
                // Constant-folding is allowed only after recursively proving
                // the source operators and verifying the exact folded bits.
                Code::Constant(bits) if span == (bits, bits) => span,
                _ => return None,
            }
        }
        _ => return None,
    };
    (bounds.0 >= I32_BOUNDS.0 && bounds.1 <= I32_BOUNDS.1).then_some(bounds)
}

pub fn leaf(project: &CheckedProject, worker: &FnDef, kind: TypedTaskKind) -> bool {
    if !signature(worker, kind) { return false; }
    let Ok(Some(body)) = executable_body(project, worker) else { return false };
    let parameter = &worker.params[0].0;
    let returns_bounded_i32 = |expr: &Expr| {
        let mut nodes = LEAF_EXPR_NODES;
        bounded_int32(project, expr, parameter, LEAF_EXPR_DEPTH, &mut nodes).is_some()
    };
    match body.instructions.as_ref() {
        [ret] => matches!(&ret.op, Statement::Return(Some(expr)) if returns_bounded_i32(expr)),
        [fail, ret] => {
            let Statement::Evaluate(expr) = &fail.op else { return false };
            let Some(call) = project.resolutions.get(expr.id as usize)
                .and_then(|res| Call::lower(expr, res)) else { return false };
            matches!((call.target, call.arguments()), (CallTarget::Builtin("Assert"), [arg])
                if matches!(&arg.kind, ExprKind::Bool(false)))
                && matches!(&ret.op, Statement::Return(Some(expr)) if returns_bounded_i32(expr))
        }
        _ => false,
    }
}
