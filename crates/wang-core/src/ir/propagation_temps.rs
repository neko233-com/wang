//! Narrow non-retention proof for strong arguments of synchronous Wang observers.
use std::cell::Cell;

use super::{executable_body, Body, Call, CallTarget, Statement};
use crate::ast::{Expr, ExprId, ExprKind};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::types::{InlineSum, InlineVariant, IntTy, SumPayload, Type};

#[derive(Clone, Copy, Eq, PartialEq)]
enum Site {
    ResultTry,
    Direct,
}

// The Result-only observer may prove one exact reader expression. The
// nested proof has no hop of its own and ordinary observers never get one.
#[derive(Clone, Copy)]
struct ReaderHop<'a> {
    observer: &'a FnDef,
    used: &'a Cell<Option<ExprId>>,
}

#[derive(Clone, Copy)]
enum ObserverReturn {
    ScalarOrResult,
    ScalarOption(SumPayload),
    WeakI64,
}

impl ObserverReturn {
    fn accepts_owner(self, ty: &Type) -> bool {
        match self {
            Self::WeakI64 => i64_owner(ty),
            Self::ScalarOrResult | Self::ScalarOption(_) => integer_strong(ty),
        }
    }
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
        CallTarget::Extension { module, name, .. } => (module, name),
        _ => return Err(first),
    };
    let target = project
        .functions
        .get(&format!("m{module}::{name}"))
        .ok_or(first)?;
    let result_extension = site == Site::ResultTry
        && matches!(call.target, CallTarget::Extension { .. });
    if result_extension && !implicit_result_extension(project, operand, call, target, module, name) {
        return Err(first);
    }
    // Neither an arbitrary Option (which may own an Rc) nor a weak result
    // alone proves a borrow. Check the return expressions below as well.
    let direct = site == Site::Direct
        && matches!(call.target, CallTarget::Function { is_extern: false, .. })
        && target.annotations.is_empty()
        && project.types.get(operand.id as usize) == Some(&target.ret);
    let returns = match target.ret.direct_inline_sum() {
        Some(layout) if layout.is_bool_int_result() => ObserverReturn::ScalarOrResult,
        Some(layout @ InlineSum::Option(payload)) if direct && layout.float_option().is_none() => {
            ObserverReturn::ScalarOption(payload)
        }
        _ if site == Site::Direct && scalar(&target.ret) => ObserverReturn::ScalarOrResult,
        _ if direct && weak_i64(&target.ret) => ObserverReturn::WeakI64,
        _ => return Err(first),
    };
    let marker = matches!(target.annotations.as_slice(), [a] if a.name == crate::ast::EXTENSION_ANNOTATION);
    if target.is_async
        || !(target.annotations.is_empty() || (site == Site::Direct && marker))
        || !target.type_params.is_empty()
        || target.generic_instance.is_some()
        || !target.take_params.is_empty()
        || !target.mutable_params.is_empty()
        || target
            .params
            .iter()
            .any(|(_, ty)| !scalar(ty) && !returns.accepts_owner(ty))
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
    if site == Site::Direct || result_extension {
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
    let read_site = Cell::new(None);
    let reader = (site == Site::ResultTry && !result_extension && private_ordinary(target, module, name)
        && project.types.get(operand.id as usize) == Some(&target.ret)
        && target.params.len() == call.arguments().len()
        && !call.transfers()
        && call.arguments().iter().zip(&target.params).enumerate().all(|(index, (arg, (_, ty)))| {
            !call.borrows_argument_mutably(index) && project.types.get(arg.id as usize) == Some(ty)
                && (!integer_strong(ty) || looks_owning(project, arg) || local(project, arg))
        }))
        .then_some(ReaderHop { observer: target, used: &read_site });
    if !observer_body(project, body, &target.params, site, returns, reader) {
        return Err(first);
    }
    Ok(Some(StrongTemporaryCall {
        call,
        module,
        name,
        owned: owning.into_iter().map(|(i, _)| i).collect(),
    }))
}

// A propagation-only extension proof must bind the written member and
// every checked operand, including the implicit receiver in formal slot 0.
fn implicit_result_extension(
    project: &CheckedProject, operand: &Expr, call: Call<'_>, target: &FnDef,
    module: usize, name: &str,
) -> bool {
    let ExprKind::Call { callee, .. } = &operand.kind else { return false; };
    let ExprKind::Field { name: member, .. } = &callee.kind else { return false; };
    member == name && private_ordinary(target, module, name)
        && call.operands().count() == target.params.len()
        && project.types.get(operand.id as usize) == Some(&target.ret)
        && call.operands().zip(&target.params).all(|(arg, (_, expected))| {
            project.types.get(arg.id as usize) == Some(expected)
        })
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
                && observer_value(project, arg, params, Site::Direct, None)
        }
        _ => false,
    }
}

fn weak_i64(ty: &Type) -> bool {
    matches!(ty, Type::Weak(inner) if **inner == Type::Int(IntTy::I64))
}

fn i64_owner(ty: &Type) -> bool {
    matches!(ty, Type::Rc(inner) | Type::Arc(inner) if **inner == Type::Int(IntTy::I64))
}

// Downgrade acquires its own weak count before the caller releases the
// temporary strong arguments. Only a direct return can use this rule; it
// does not make a weak handle an admissible local, scalar or call operand.
fn weak_return(project: &CheckedProject, value: &Expr, params: &[(String, Type)]) -> bool {
    let Some(call) = resolved(project, value) else {
        return false;
    };
    let CallTarget::BuiltinMethod {
        name: "Downgrade",
        receiver,
    } = call.target
    else {
        return false;
    };
    let ExprKind::Ident(name) = &receiver.kind else {
        return false;
    };
    call.arguments().is_empty()
        && project.types.get(value.id as usize).is_some_and(weak_i64)
        && local(project, receiver)
        && params.iter().any(|(param, ty)| {
            param == name && i64_owner(ty) && project.types.get(receiver.id as usize) == Some(ty)
        })
}

fn private_ordinary(f: &FnDef, module: usize, name: &str) -> bool {
    f.module == module && f.name == name && f.key == format!("m{module}::{name}")
        && !f.is_pub && !f.is_async && !f.is_extern && f.dll.is_none()
        && f.annotations.is_empty() && f.type_params.is_empty() && f.generic_instance.is_none()
        && f.take_params.is_empty() && f.mutable_params.is_empty()
}

fn prove_reader(project: &CheckedProject, expr: &Expr, call: Call<'_>, hop: ReaderHop<'_>) -> bool {
    let CallTarget::Function { module, name, is_extern: false } = call.target else { return false; };
    if hop.used.get().is_some() || module != hop.observer.module || name == hop.observer.name
        || call.transfers()
    {
        return false;
    }
    let Some(reader) = project.functions.get(&format!("m{module}::{name}")) else { return false; };
    if !private_ordinary(reader, module, name) || !scalar(&reader.ret)
        || project.types.get(expr.id as usize) != Some(&reader.ret)
        || reader.params.len() != call.arguments().len()
    {
        return false;
    }

    let mut borrowed = false;
    for (index, (argument, (_, wanted))) in call.arguments().iter().zip(&reader.params).enumerate() {
        if call.borrows_argument_mutably(index) || project.types.get(argument.id as usize) != Some(wanted) {
            return false;
        }
        if integer_strong(wanted) {
            let ExprKind::Ident(name) = &argument.kind else { return false; };
            // The enclosing scan rejects shadowing strong formals. Res::None
            // distinguishes a local formal from a same-named global/import.
            if !local(project, argument) || !hop.observer.params.iter()
                .any(|(formal, ty)| formal == name && ty == wanted)
            {
                return false;
            }
            borrowed = true;
        } else if !scalar(wanted)
            || !observer_value(project, argument, &hop.observer.params, Site::ResultTry, None)
        {
            return false;
        }
    }
    if !borrowed { return false; }

    let Ok(Some(body)) = executable_body(project, reader) else { return false; };
    let [only] = body.instructions.as_ref() else { return false; };
    let Statement::Return(Some(value)) = &only.op else { return false; };
    if project.types.get(value.id as usize) != Some(&reader.ret)
        || !observer_value(project, value, &reader.params, Site::ResultTry, None)
    {
        return false;
    }
    hop.used.set(Some(expr.id));
    true
}

fn observer_body(
    project: &CheckedProject,
    body: &Body,
    params: &[(String, Type)],
    site: Site,
    returns: ObserverReturn,
    reader: Option<ReaderHop<'_>>,
) -> bool {
    let mut safe = true;
    for instruction in body.executable_prefix() {
        safe &= match &instruction.op {
            Statement::Bind { name, init } => {
                !params.iter().any(|(param, ty)| param == name && strong(ty))
                    && observer_value(project, init, params, site, reader)
            }
            Statement::Return(Some(value)) => match returns {
                ObserverReturn::ScalarOrResult => observer_value(project, value, params, site, reader),
                ObserverReturn::ScalarOption(payload) => {
                    scalar_option_return(project, value, params, payload)
                }
                ObserverReturn::WeakI64 => weak_return(project, value, params),
            },
            Statement::Branch {
                condition,
                if_true,
                if_false,
            } => {
                observer_value(project, condition, params, site, reader)
                    && observer_body(project, if_true, params, site, returns, reader)
                    && if_false
                        .as_ref()
                        .is_none_or(|other| observer_body(project, other, params, site, returns, reader))
            }
            Statement::Scope(body) => observer_body(project, body, params, site, returns, reader),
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
    reader: Option<ReaderHop<'_>>,
) -> bool {
    let Some(ty) = project.types.get(expr.id as usize) else {
        return false;
    };
    if !scalar(ty) && !ty.direct_inline_sum().is_some_and(InlineSum::is_bool_int_result) {
        return false;
    }
    let value = |expr| observer_value(project, expr, params, site, reader);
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
                        layout,
                        ..
                    },
                    [payload],
                ) if layout.is_bool_int_result() => value(payload),
                (CallTarget::Function { .. }, _) if site == Site::ResultTry => {
                    reader.is_some_and(|proof| prove_reader(project, expr, call, proof))
                }
                _ => false,
            }
        }
        _ => false,
    }
}
