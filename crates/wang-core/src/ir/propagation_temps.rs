//! Narrow non-retention proof for strong argument temporaries in Result.Try.
use super::{executable_body, Body, Call, CallTarget, Statement};
use crate::ast::{Expr, ExprKind};
use crate::checker::{CheckedProject, Res};
use crate::types::{InlineSum, Type};

pub struct ResultTemporaryCall<'a> {
    pub call: Call<'a>,
    pub module: usize,
    pub name: &'a str,
    /// Argument positions in evaluation order; each carries one owned strong reference.
    pub owned: Vec<usize>,
}

/// Only the outer call of a checked propagation operand is in this contract.
/// An error points to the inline argument for which no borrow was proved.
pub fn checked_result_temporary_call<'a>(
    project: &'a CheckedProject,
    operand: &'a Expr,
) -> Result<Option<ResultTemporaryCall<'a>>, &'a Expr> {
    let ExprKind::Call { args, .. } = &operand.kind else {
        return Ok(None);
    };
    let call = resolved(project, operand);
    let operands: Vec<_> = if let Some(call) = call {
        call.operands().collect()
    } else {
        args.iter().collect()
    };
    let owning: Vec<_> = operands
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, arg)| looks_owning(project, arg))
        .collect();
    let Some(&(_, first)) = owning.first() else {
        return Ok(None);
    };
    let Some(
        call @ Call {
            target:
                CallTarget::Function {
                    module,
                    name,
                    is_extern: false,
                },
            ..
        },
    ) = call
    else {
        return Err(first);
    };
    let target = project
        .functions
        .get(&format!("m{module}::{name}"))
        .ok_or(first)?;
    if target.is_async
        || !target.annotations.is_empty()
        || !target.type_params.is_empty()
        || target.generic_instance.is_some()
        || !target.take_params.is_empty()
        || !target.mutable_params.is_empty()
        || !matches!(target.ret.direct_inline_sum(), Some(InlineSum::Result(..)))
        || target
            .params
            .iter()
            .any(|(_, ty)| !scalar(ty) && !integer_strong(ty))
    {
        return Err(first);
    }
    for &(index, arg) in &owning {
        if !target
            .params
            .get(index)
            .is_some_and(|(_, ty)| fresh_strong(project, arg, ty))
        {
            return Err(arg);
        }
    }
    let body = executable_body(project, target)
        .ok()
        .flatten()
        .ok_or(first)?;
    if !observer_body(project, body, &target.params) {
        return Err(first);
    }
    Ok(Some(ResultTemporaryCall {
        call,
        module,
        name,
        owned: owning.into_iter().map(|(i, _)| i).collect(),
    }))
}

fn resolved<'a>(project: &'a CheckedProject, expr: &'a Expr) -> Option<Call<'a>> {
    Call::lower(expr, project.resolutions.get(expr.id as usize)?)
}

fn strong(ty: &Type) -> bool {
    matches!(ty, Type::Rc(_) | Type::Arc(_))
}

fn integer_strong(ty: &Type) -> bool {
    matches!(ty, Type::Rc(inner) | Type::Arc(inner) if matches!(inner.as_ref(), Type::Int(_) | Type::UInt(_)))
}

fn scalar(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Bool | Type::Int(_) | Type::UInt(_) | Type::LitInt(_)
    )
}

fn local(project: &CheckedProject, expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Ident(_))
        && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
}

fn looks_owning(project: &CheckedProject, expr: &Expr) -> bool {
    if let ExprKind::Cast { expr, .. } = &expr.kind {
        return looks_owning(project, expr);
    }
    let typed = matches!(expr.kind, ExprKind::Call { .. } | ExprKind::Match { .. })
        && project.types.get(expr.id as usize).is_some_and(strong);
    // The call site's contextual Any type must not erase a recognized producer.
    typed
        || resolved(project, expr).is_some_and(|call| match call.target {
            CallTarget::Builtin("Rc.New" | "Arc.New") => true,
            CallTarget::BuiltinMethod {
                name: "Clone",
                receiver,
            } => project.types.get(receiver.id as usize).is_some_and(strong),
            _ => false,
        })
}

fn fresh_strong(project: &CheckedProject, expr: &Expr, ty: &Type) -> bool {
    if !integer_strong(ty) || project.types.get(expr.id as usize) != Some(ty) {
        return false;
    }
    let Some(call) = resolved(project, expr) else {
        return false;
    };
    match (call.target, ty, call.arguments()) {
        (CallTarget::Builtin("Rc.New"), Type::Rc(_), [arg])
        | (CallTarget::Builtin("Arc.New"), Type::Arc(_), [arg]) => {
            project.types.get(arg.id as usize).is_some_and(scalar)
        }
        (
            CallTarget::BuiltinMethod {
                name: "Clone",
                receiver,
            },
            _,
            [],
        ) => local(project, receiver) && project.types.get(receiver.id as usize) == Some(ty),
        _ => false,
    }
}

fn observer_body(project: &CheckedProject, body: &Body, params: &[(String, Type)]) -> bool {
    let mut safe = true;
    for instruction in body.executable_prefix() {
        safe &= match &instruction.op {
            Statement::Bind { name, init } => {
                !params.iter().any(|(param, ty)| param == name && strong(ty))
                    && observer_value(project, init, params)
            }
            Statement::Return(Some(value)) => observer_value(project, value, params),
            Statement::Branch {
                condition,
                if_true,
                if_false,
            } => {
                observer_value(project, condition, params)
                    && observer_body(project, if_true, params)
                    && if_false
                        .as_ref()
                        .is_none_or(|other| observer_body(project, other, params))
            }
            Statement::Scope(body) => observer_body(project, body, params),
            _ => false,
        };
        if !safe {
            return false;
        }
    }
    true
}

// Only a copied scalar or a scalar Result can leave any recognized operation.
// In particular, no bare reference formal can be used as an expression value.
fn observer_value(project: &CheckedProject, expr: &Expr, params: &[(String, Type)]) -> bool {
    let Some(ty) = project.types.get(expr.id as usize) else {
        return false;
    };
    if !scalar(ty) && !matches!(ty.direct_inline_sum(), Some(InlineSum::Result(..))) {
        return false;
    }
    let value = |expr| observer_value(project, expr, params);
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Bool(_) => true,
        ExprKind::Ident(_) => local(project, expr),
        ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => value(expr),
        ExprKind::Binary { left, right, .. } => value(left) && value(right),
        ExprKind::Call { .. } => {
            let Some(call) = resolved(project, expr) else {
                return false;
            };
            match (call.target, call.arguments()) {
                (
                    CallTarget::BuiltinMethod {
                        name: "Get",
                        receiver,
                    },
                    [],
                ) => {
                    let ExprKind::Ident(name) = &receiver.kind else {
                        return false;
                    };
                    local(project, receiver)
                        && params.iter().any(|(param, ty)| {
                            param == name
                                && integer_strong(ty)
                                && project.types.get(receiver.id as usize) == Some(ty)
                        })
                }
                (
                    CallTarget::InlineSum {
                        layout: InlineSum::Result(..),
                        ..
                    },
                    [payload],
                ) => value(payload),
                _ => false,
            }
        }
        _ => false,
    }
}
