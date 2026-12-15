//! Narrow non-retention proof for strong arguments of synchronous Wang observers.
use super::{executable_body, Body, Call, CallTarget, Statement};
use crate::ast::{Expr, ExprKind};
use crate::checker::{CheckedProject, Res};
use crate::types::{InlineSum, InlineVariant, SumPayload, Type};

#[derive(Clone, Copy, Eq, PartialEq)]
enum Site {
    ResultTry,
    Direct,
}

pub struct StrongTemporaryCall<'a> {
    pub call: Call<'a>,
    pub module: usize,
    pub name: &'a str,
    /// Positions in Call::operands() order, including an extension receiver at zero.
    /// Each listed position carries exactly one fresh strong reference.
    pub owned: Vec<usize>,
}

/// A missing proof never authorizes a release. Unlike Result.Try, an
/// ordinary call need not have a temporary-borrow contract to be legal.
pub fn checked_direct_temporary_call<'a>(
    project: &'a CheckedProject,
    source: &'a Expr,
) -> Option<StrongTemporaryCall<'a>> {
    prove(project, source, Site::Direct).ok().flatten()
}

/// Only the outer call of a checked propagation operand is in this contract.
/// An error points to the inline argument for which no borrow was proved.
pub fn checked_result_temporary_call<'a>(
    project: &'a CheckedProject,
    operand: &'a Expr,
) -> Result<Option<StrongTemporaryCall<'a>>, &'a Expr> {
    prove(project, operand, Site::ResultTry)
}

fn prove<'a>(
    project: &'a CheckedProject,
    operand: &'a Expr,
    site: Site,
) -> Result<Option<StrongTemporaryCall<'a>>, &'a Expr> {
    let ExprKind::Call { args, .. } = &operand.kind else {
        return Ok(None);
    };
    let Some(call) = resolved(project, operand) else {
        return match args.iter().find(|arg| looks_owning(project, arg)) {
            Some(arg) => Err(arg),
            None => Ok(None),
        };
    };
    let owning: Vec<_> = call
        .operands()
        .enumerate()
        .filter(|(_, arg)| looks_owning(project, arg))
        .collect();
    let Some(&(_, first)) = owning.first() else {
        return Ok(None);
    };
    let (module, name) = match call.target {
        CallTarget::Function {
            module,
            name,
            is_extern: false,
        } => (module, name),
        CallTarget::Extension { module, name, .. } if site == Site::Direct => (module, name),
        _ => return Err(first),
    };
    let target = project
        .functions
        .get(&format!("m{module}::{name}"))
        .ok_or(first)?;
    let result = matches!(target.ret.direct_inline_sum(), Some(InlineSum::Result(..)));
    // Only a free direct call may return the scalar Option carrier. An
    // Option<rc<int64>> has an owner even though None uses a zero word.
    let option = match target.ret.direct_inline_sum() {
        Some(InlineSum::Option(payload))
            if site == Site::Direct
                && matches!(call.target, CallTarget::Function { is_extern: false, .. })
                && target.annotations.is_empty()
                && project.types.get(operand.id as usize) == Some(&target.ret) =>
        {
            Some(payload)
        }
        _ => None,
    };
    let marker = matches!(target.annotations.as_slice(), [a] if a.name == "extension");
    if target.is_async
        || !(target.annotations.is_empty() || (site == Site::Direct && marker))
        || !target.type_params.is_empty()
        || target.generic_instance.is_some()
        || !target.take_params.is_empty()
        || !target.mutable_params.is_empty()
        || !(result || option.is_some() || (site == Site::Direct && scalar(&target.ret)))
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
    if site == Site::Direct {
        // Extension metadata has no mode bits of its own. Verify the actual
        // declaration as well as the resolved call before using operand slots.
        if target.is_extern
            || target.module != module
            || target.name != name
            || target.params.len() != call.operands().count()
            || call.transfers()
            || (0..target.params.len()).any(|i| call.borrows_argument_mutably(i))
        {
            return Err(first);
        }
        // Only a checked local can accompany fresh handles as a borrowed one.
        for (arg, (_, ty)) in call.operands().zip(&target.params) {
            if strong(ty)
                && !looks_owning(project, arg)
                && !(local(project, arg) && project.types.get(arg.id as usize) == Some(ty))
            {
                return Err(arg);
            }
        }
    }
    let body = executable_body(project, target)
        .ok()
        .flatten()
        .ok_or(first)?;
    if !observer_body(project, body, &target.params, site, option) {
        return Err(first);
    }
    Ok(Some(StrongTemporaryCall {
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

// Admit only a resolved constructor at each executable return. Never
// authorize a drop just because an opaque expression has an Option type.
fn scalar_option_return(
    project: &CheckedProject,
    value: &Expr,
    params: &[(String, Type)],
    payload: SumPayload,
) -> bool {
    let Some(call) = resolved(project, value) else {
        return false;
    };
    let CallTarget::InlineSum { variant, layout } = call.target else {
        return false;
    };
    if layout != InlineSum::Option(payload)
        || project.types.get(value.id as usize) != Some(&layout.ty())
    {
        return false;
    }
    match (variant, call.arguments()) {
        (InlineVariant::None, []) => true,
        (InlineVariant::Some, [arg]) => {
            project.types.get(arg.id as usize) == Some(&payload.ty())
                && observer_value(project, arg, params, Site::Direct)
        }
        _ => false,
    }
}

fn observer_body(
    project: &CheckedProject,
    body: &Body,
    params: &[(String, Type)],
    site: Site,
    option: Option<SumPayload>,
) -> bool {
    let mut safe = true;
    for instruction in body.executable_prefix() {
        safe &= match &instruction.op {
            Statement::Bind { name, init } => {
                !params.iter().any(|(param, ty)| param == name && strong(ty))
                    && observer_value(project, init, params, site)
            }
            Statement::Return(Some(value)) => match option {
                Some(payload) => scalar_option_return(project, value, params, payload),
                None => observer_value(project, value, params, site),
            },
            Statement::Branch {
                condition,
                if_true,
                if_false,
            } => {
                observer_value(project, condition, params, site)
                    && observer_body(project, if_true, params, site, option)
                    && if_false
                        .as_ref()
                        .is_none_or(|other| observer_body(project, other, params, site, option))
            }
            Statement::Scope(body) => observer_body(project, body, params, site, option),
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
fn observer_value(
    project: &CheckedProject,
    expr: &Expr,
    params: &[(String, Type)],
    site: Site,
) -> bool {
    let Some(ty) = project.types.get(expr.id as usize) else {
        return false;
    };
    if !scalar(ty) && !matches!(ty.direct_inline_sum(), Some(InlineSum::Result(..))) {
        return false;
    }
    let value = |expr| observer_value(project, expr, params, site);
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
                (CallTarget::BuiltinMethod { name, receiver }, [])
                    if name == "Get" || (site == Site::Direct && name == "StrongCount") =>
                {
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
