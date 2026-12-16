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

// This proof is shared by the checked VM and the sealed FS codegen. A
// valid expression can either be known or depend on the one immutable
// parameter. VM canonicalizes per operation; the typed-only native path
// does the same. No other native function uses this width policy.
#[derive(Clone, Copy)]
enum Int32LeafValue {
    ParameterDependent,
    Constant(i32),
}

const LEAF_EXPR_DEPTH: u8 = 8;
const LEAF_EXPR_NODES: u8 = 31;

fn checked_int32_leaf(
    project: &CheckedProject, expr: &Expr, parameter: &str, depth: u8, nodes: &mut u8,
) -> Option<Int32LeafValue> {
    use Int32LeafValue::{Constant, ParameterDependent};

    if depth == 0 || *nodes == 0 { return None; }
    *nodes -= 1;
    let nominal = Type::Int(IntTy::I32);
    if project.types.get(expr.id as usize) != Some(&nominal) { return None; }
    let res = project.resolutions.get(expr.id as usize)?;
    match (&expr.kind, res) {
        (ExprKind::Ident(name), Res::None) if name == parameter => Some(ParameterDependent),
        (ExprKind::Int(n), Res::None) => Some(Constant(i32::try_from(*n).ok()?)),
        (ExprKind::Unary { op: UnOp::Neg, expr: inner }, Res::Compute { op }) => {
            if op.code != Code::Unary(UnOp::Neg) { return None; }
            if let (ExprKind::Int(magnitude), None) = (&inner.kind, op.integer) {
                // The checker models a negative token pair as one signed
                // literal, including MIN. Only this synthetic literal may
                // carry its positive magnitude through the wider type.
                if depth <= 1 || *nodes == 0
                    || project.types.get(inner.id as usize) != Some(&Type::Int(IntTy::I64))
                    || !matches!(project.resolutions.get(inner.id as usize), Some(Res::None))
                    || *magnitude < 0
                {
                    return None;
                }
                *nodes -= 1;
                let signed = i32::try_from(magnitude.checked_neg()?).ok()?;
                Some(Constant(signed))
            } else {
                if op.integer != Some(Integer::Signed(IntTy::I32)) { return None; }
                Some(match checked_int32_leaf(project, inner, parameter, depth - 1, nodes)? {
                    Constant(n) => Constant(n.wrapping_neg()),
                    ParameterDependent => ParameterDependent,
                })
            }
        }
        (ExprKind::Binary { op: binary, left, right }, Res::Compute { op }) => {
            if !matches!(binary, BinOp::Add | BinOp::Sub | BinOp::Mul)
                || op.integer != Some(Integer::Signed(IntTy::I32))
            {
                return None;
            }
            let a = checked_int32_leaf(project, left, parameter, depth - 1, nodes)?;
            let b = checked_int32_leaf(project, right, parameter, depth - 1, nodes)?;
            let value = match (a, b) {
                (Constant(a), Constant(b)) => Constant(match binary {
                    BinOp::Add => a.wrapping_add(b),
                    BinOp::Sub => a.wrapping_sub(b),
                    BinOp::Mul => a.wrapping_mul(b),
                    _ => return None,
                }),
                _ => ParameterDependent,
            };
            match op.code {
                Code::Binary(checked) if checked == *binary => Some(value),
                // Even a folded op must have allowed source operands and
                // the exact canonical signed bits.
                Code::Constant(bits)
                    if matches!(value, Constant(expected) if i64::from(expected) == bits) =>
                {
                    Some(value)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn leaf(project: &CheckedProject, worker: &FnDef, kind: TypedTaskKind) -> bool {
    if !signature(worker, kind) { return false; }
    let Ok(Some(body)) = executable_body(project, worker) else { return false };
    let parameter = &worker.params[0].0;
    let returns_checked_i32 = |expr: &Expr| {
        let mut nodes = LEAF_EXPR_NODES;
        checked_int32_leaf(project, expr, parameter, LEAF_EXPR_DEPTH, &mut nodes).is_some()
    };
    match body.instructions.as_ref() {
        [ret] => matches!(&ret.op, Statement::Return(Some(expr)) if returns_checked_i32(expr)),
        [fail, ret] => {
            let Statement::Evaluate(expr) = &fail.op else { return false };
            let Some(call) = project.resolutions.get(expr.id as usize)
                .and_then(|res| Call::lower(expr, res)) else { return false };
            matches!((call.target, call.arguments()), (CallTarget::Builtin("Assert"), [arg])
                if matches!(&arg.kind, ExprKind::Bool(false)))
                && matches!(&ret.op, Statement::Return(Some(expr)) if returns_checked_i32(expr))
        }
        _ => false,
    }
}
