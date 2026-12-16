//! Exact same-module erasure provenance. This is not dynamic type inference.
use super::super::{CheckedProject, FnDef, Res, StructDef};
use crate::ast::{Expr, ExprId, ExprKind, Stmt};
use crate::ir::ConstructorPlan;
use crate::types::Type;
use std::collections::HashSet;

#[derive(Clone, Copy)]
enum Origin {
    Raw,
    Param(usize),
}

// Bound nested expressions and call chains, including recursion, separately
// for each site. An exhausted proof must never turn unknown into a view.
const PROOF_STEPS: usize = 64;

pub(super) fn erases(ty: &Type) -> bool {
    matches!(ty, Type::Any | Type::TypeParam)
}

pub(super) enum ViewReturn {
    Erased,
    ReadonlyField,
}

impl ViewReturn {
    pub(super) fn diagnostic(self) -> &'static str {
        match self {
            Self::Erased => "a synchronous helper returns an erased memview; return a byte copy or scalar",
            Self::ReadonlyField => "a synchronous helper returns a readonly field holding an erased memview; return a byte copy or scalar",
        }
    }
}

pub(super) fn readonly_opaque_class(def: &StructDef) -> bool {
    !def.is_value
        && def.type_params.is_empty()
        && def.generic_instance.is_none()
        && def.implements.is_empty()
        && matches!(def.fields.as_slice(), [(name, Type::Any, _)]
            if def.readonly_fields.contains(name))
}

#[derive(Default)]
pub(super) struct PreErasure {
    raw: HashSet<ExprId>,
    erase_cast: HashSet<ExprId>,
}

impl PreErasure {
    pub(super) fn observe(&mut self, expr: &Expr, actual: &Type) {
        if *actual == Type::MemView {
            self.raw.insert(expr.id);
        } else if erases(actual) && matches!(expr.kind, ExprKind::Cast { .. }) {
            self.erase_cast.insert(expr.id);
        }
    }

    pub(super) fn known_view_return(
        &self, project: &CheckedProject, module: usize, site: ExprId,
    ) -> Option<ViewReturn> {
        let mut remaining = PROOF_STEPS;
        let target = exact_target(project, module, site, &mut remaining)?;
        let (value, carrier) = match &target.ret {
            Type::Struct(key) => {
                let definition = project.structs.get(key)?;
                if definition.module != module || !readonly_opaque_class(definition) {
                    return None;
                }
                let (body, local) = return_with_alias(project, target, &mut remaining)?;
                let plan = ConstructorPlan::lower(project, body).ok()?;
                if plan.definition.key != *key {
                    return None;
                }
                let mut fields = plan.initializers();
                let field = fields.next()?.ok()?;
                if fields.next().is_some() || *field.ty != Type::Any {
                    return None;
                }
                let value = alias_operand(project, field.expression, local)?;
                (value, ViewReturn::ReadonlyField)
            }
            ty if erases(ty) => (erased_return(project, target, &mut remaining)?, ViewReturn::Erased),
            _ => return None,
        };
        matches!(
            expression(project, module, value, target.params.as_slice(), self, &mut remaining),
            Some(Origin::Raw)
        ).then_some(carrier)
    }
}

fn exact_target<'a>(
    project: &'a CheckedProject,
    module: usize,
    site: ExprId,
    remaining: &mut usize,
) -> Option<&'a FnDef> {
    *remaining = remaining.checked_sub(1)?;
    let Res::Fn { module: owner, name, is_extern: false, .. } =
        project.resolutions.get(site as usize)?
    else {
        return None;
    };
    if *owner != module {
        return None;
    }
    let key = format!("m{owner}::{name}");
    let target = project.functions.get(&key)?;
    if target.key != key || target.is_async || target.is_extern
        || target.is_specialization_template()
        || target.generic_instance.is_some()
        || !target.take_params.is_empty() || !target.mutable_params.is_empty()
    {
        return None;
    }
    Some(target)
}

fn direct_return(target: &FnDef) -> Option<&Expr> {
    let [Stmt::Return { value: Some(value), .. }] = target.body.as_ref()?.stmts.as_slice()
    else {
        return None;
    };
    Some(value)
}

/// Charge a single immediate lexical alias before any use of its initializer.
/// Callers must still prove that the exact checked operand names the binding.
fn return_with_alias<'a>(
    project: &CheckedProject,
    target: &'a FnDef,
    remaining: &mut usize,
) -> Option<(&'a Expr, Option<(&'a str, &'a Expr)>)> {
    if let Some(value) = direct_return(target) {
        return Some((value, None));
    }
    let [
        Stmt::Let { name, mutable: false, init, .. },
        Stmt::Return { value: Some(value), .. },
    ] = target.body.as_ref()?.stmts.as_slice() else {
        return None;
    };
    *remaining = remaining.checked_sub(1)?;
    let key = format!("m{}::{name}", target.module);
    if !target.annotations.is_empty()
        || target.params.iter().any(|(param, _)| param == name)
        || project.globals.contains_key(&key)
        || project.functions.contains_key(&key)
        || project.modules.get(target.module)?.aliases.contains_key(name)
        || !matches!(project.types.get(init.id as usize), Some(Type::Any))
    {
        return None;
    }
    Some((value, Some((name.as_str(), init))))
}

fn alias_operand<'a>(
    project: &CheckedProject,
    operand: &'a Expr,
    alias: Option<(&str, &'a Expr)>,
) -> Option<&'a Expr> {
    let Some((name, initializer)) = alias else { return Some(operand); };
    // Only a checked Any local operand can name the fresh binding. Never
    // substitute it inside a larger expression or through a resolved symbol.
    if !matches!(&operand.kind, ExprKind::Ident(operand_name) if operand_name == name)
        || !matches!(project.resolutions.get(operand.id as usize), Some(Res::None))
        || !matches!(project.types.get(operand.id as usize), Some(Type::Any))
    {
        return None;
    }
    Some(initializer)
}

fn erased_return<'a>(
    project: &CheckedProject,
    target: &'a FnDef,
    remaining: &mut usize,
) -> Option<&'a Expr> {
    let (value, alias) = return_with_alias(project, target, remaining)?;
    alias_operand(project, value, alias)
}

fn call_result(
    project: &CheckedProject,
    module: usize,
    site: ExprId,
    pre: &PreErasure,
    remaining: &mut usize,
) -> Option<Origin> {
    let target = exact_target(project, module, site, remaining)?;
    // Keep the class proof at the charged producer. Ordinary erased
    // forwarding must not start tracking or reinterpreting aggregate values.
    if !erases(&target.ret) {
        return None;
    }
    let value = erased_return(project, target, remaining)?;
    expression(project, module, value, target.params.as_slice(), pre, remaining)
}

fn expression(
    project: &CheckedProject,
    module: usize,
    expr: &Expr,
    params: &[(String, Type)],
    pre: &PreErasure,
    remaining: &mut usize,
) -> Option<Origin> {
    *remaining = remaining.checked_sub(1)?;
    if pre.raw.contains(&expr.id) {
        return Some(Origin::Raw);
    }
    match &expr.kind {
        ExprKind::Ident(name)
            if matches!(project.resolutions.get(expr.id as usize), Some(Res::None)) =>
        {
            params.iter()
                .position(|(param, ty)| param == name && erases(ty))
                .map(Origin::Param)
        }
        ExprKind::Cast { expr: inner, .. }
            if pre.erase_cast.contains(&expr.id) =>
        {
            expression(project, module, inner, params, pre, remaining)
        }
        ExprKind::Call { args, .. } => match call_result(project, module, expr.id, pre, remaining)? {
            Origin::Raw => Some(Origin::Raw),
            Origin::Param(index) => expression(project, module, args.get(index)?, params, pre, remaining),
        },
        _ => None,
    }
}
