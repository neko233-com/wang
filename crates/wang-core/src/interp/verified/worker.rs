//! Positive allowlists for local scalar execution. Validate the entire checked
//! program, including private helpers and untaken branches.
use super::error;
use crate::ast::{BinOp, Expr, ExprKind};
use crate::checker::{CheckedProject, Res};
use crate::ir::{self, Body, Call, CallTarget, Code, Place, Statement, Update};
use crate::types::IntTy;
use crate::{Diagnostic, Span, Type};

const MAX_EXPORTS: usize = 256;
const MAX_PARAMS: usize = 32;
pub(super) const CLOCK_MODULE: &str = "Time";
const CLOCK: &str = "Time.NowMs";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Preview,
    Request,
}

impl Role {
    fn code(self) -> &'static str {
        match self {
            Self::Preview => "E_SESSION_WORKER_SHAPE",
            Self::Request => "E_SESSION_REQUEST_SHAPE",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Preview => "preview",
            Self::Request => "request",
        }
    }
}

fn scalar(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(IntTy::I64))
}

fn shape(project: &CheckedProject, module: usize, span: Span, message: &str, role: Role) -> Vec<Diagnostic> {
    vec![Diagnostic::error_code(
        project.modules.get(module).map(|m| m.source.clone()),
        span,
        role.code(),
        message,
    )]
}

pub(super) fn check(project: &CheckedProject, exports: usize) -> Result<(), Vec<Diagnostic>> {
    check_graph(project, exports, Role::Preview)
}

pub(super) fn check_request(project: &CheckedProject, exports: usize) -> Result<(), Vec<Diagnostic>> {
    if !project.globals.is_empty() {
        let message = "request services cannot declare globals";
        return Err(match project.globals_in_initialization_order().next() {
            Some(global) => shape(project, global.module, global.span, message, Role::Request),
            None => error(Role::Request.code(), message),
        });
    }
    // Manifest admission is a namespace ceiling, not an effects proof.
    // Close the exact builtin set independently, including unused bodies,
    // and refuse any source-level package/capability requirement.
    if project.required_capabilities().next().is_some()
        || project.resolutions.iter().any(|res| matches!(res, Res::Builtin { name } if name != CLOCK))
    {
        return Err(error(Role::Request.code(), "request services only allow the checked Time.NowMs clock"));
    }
    check_graph(project, exports, Role::Request)
}

fn check_graph(project: &CheckedProject, exports: usize, role: Role) -> Result<(), Vec<Diagnostic>> {
    // The preview protocol remains entirely capability-free.
    if role == Role::Preview && project.referenced_capabilities().next().is_some() {
        return Err(error("E_MODULE_DENIED", "preview workers cannot use module capabilities"));
    }
    if exports > MAX_EXPORTS || !project.structs.is_empty() || !project.interfaces.is_empty()
        || !project.enums.is_empty()
    {
        return Err(error(role.code(), "expected only scalar declarations and at most 256 services"));
    }
    for global in project.globals_in_initialization_order() {
        if !scalar(&global.ty) {
            return Err(shape(project, global.module, global.span, "preview globals must be bool or int64", role));
        }
        // The shared trusted-session gate separately restricts global
        // initializers to checked literals, or no initializer.
    }
    let mut functions: Vec<_> = project.functions.values().collect();
    functions.sort_unstable_by(|a, b| a.key.cmp(&b.key));
    for function in functions {
        let module = function.module;
        if function.is_async || function.is_extern || function.dll.is_some()
            || function.is_specialization_template() || !function.type_params.is_empty()
            || function.generic_instance.is_some() || !function.take_params.is_empty()
            || !function.mutable_params.is_empty() || function.params.len() > MAX_PARAMS
            || function.params.iter().any(|(_, t)| !scalar(t))
            || (!scalar(&function.ret) && function.ret != Type::Void)
        {
            return Err(shape(project, module, function.span, &format!("unsupported {} function signature", role.name()), role));
        }
        let statements = ir::executable_body(project, function).ok().flatten()
            .ok_or_else(|| shape(project, module, function.span, &format!("missing checked {} function body", role.name()), role))?;
        body(project, module, statements, role)?;
    }
    Ok(())
}

fn arithmetic(op: BinOp) -> bool {
    matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul)
}

fn expr_allowed(project: &CheckedProject, expr: &Expr, role: Role) -> bool {
    let n = expr.id as usize;
    let Some(ty) = project.types.get(n) else { return false };
    if !scalar(ty) && !(*ty == Type::Void && matches!(&expr.kind, ExprKind::Call { .. })) {
        return false;
    }
    let Some(res) = project.resolutions.get(n) else { return false };
    match (&expr.kind, res) {
        (ExprKind::Int(_) | ExprKind::Bool(_), Res::None) => true,
        (ExprKind::Ident(_), Res::None) => true,
        (ExprKind::Ident(_) | ExprKind::Field { .. }, Res::Global { .. }) => role == Role::Preview,
        (ExprKind::Unary { expr: inner, .. }, Res::Compute { op }) => {
            matches!(op.code, Code::Unary(_)) && expr_allowed(project, inner, role)
        }
        (ExprKind::Binary { op: operator, left, right }, Res::Compute { op }) => {
            (arithmetic(*operator) || matches!(operator,
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
                | BinOp::And | BinOp::Or))
                && matches!(op.code, Code::Binary(_) | Code::Constant(_) | Code::StopOn(_))
                && expr_allowed(project, left, role) && expr_allowed(project, right, role)
        }
        (ExprKind::Call { .. }, Res::Builtin { name }) if role == Role::Request && name == CLOCK => {
            *ty == Type::Int(IntTy::I64) && Call::lower(expr, res).is_some_and(|call| {
                matches!(call.target, CallTarget::Builtin(CLOCK)) && call.arguments().is_empty()
            })
        }
        (ExprKind::Call { .. }, Res::Fn { take_params, mutable_params, .. })
            if take_params.is_empty() && mutable_params.is_empty() => {
            let Some(call) = Call::lower(expr, res) else { return false };
            let CallTarget::Function { module, name, is_extern: false } = call.target else {
                return false;
            };
            // The qualifier of an exact direct call is not evaluated.
            // Every possible target body is checked by the outer loop.
            project.functions.contains_key(&format!("m{module}::{name}"))
                && call.operands().all(|arg| expr_allowed(project, arg, role))
        }
        _ => false,
    }
}

fn body(project: &CheckedProject, module: usize, body_: &Body, role: Role) -> Result<(), Vec<Diagnostic>> {
    for instruction in body_.instructions.iter() {
        // Deliberately inspect the full statements, not just the executable
        // prefix. New/unknown statement and operand kinds stay disallowed.
        let accepted = match &instruction.op {
            Statement::Bind { init, .. } | Statement::Evaluate(init) => expr_allowed(project, init, role),
            Statement::Assign(store) => {
                (matches!(store.destination(), Place::Local(_))
                    || (role == Role::Preview && matches!(store.destination(), Place::Global { .. })))
                    && scalar(&store.ty)
                    && (match store.update {
                        Update::Set => true,
                        Update::Compound(op) => arithmetic(op),
                    })
                    && store.operands().all(|arg| expr_allowed(project, arg, role))
            }
            Statement::Return(value) => value.as_ref().is_none_or(|arg| expr_allowed(project, arg, role)),
            Statement::Scope(block) => {
                body(project, module, block, role)?;
                true
            }
            Statement::Branch { condition, if_true, if_false }
                if project.types.get(condition.id as usize) == Some(&Type::Bool)
                    && expr_allowed(project, condition, role) =>
            {
                body(project, module, if_true, role)?;
                if let Some(block) = if_false {
                    body(project, module, block, role)?;
                }
                true
            }
            _ => false,
        };
        if !accepted {
            return Err(shape(project, module, instruction.span, &format!("unsupported checked {} operation", role.name()), role));
        }
    }
    Ok(())
}