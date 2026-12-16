//! Exact same-module erasure provenance. This is not dynamic type inference.
use super::super::{CheckedProject, Res};
use crate::ast::{Expr, ExprId, ExprKind, Stmt};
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

    pub(super) fn known_view_return(&self, project: &CheckedProject, module: usize, site: ExprId) -> bool {
        let mut remaining = PROOF_STEPS;
        matches!(call_result(project, module, site, self, &mut remaining), Some(Origin::Raw))
    }
}

fn call_result(
    project: &CheckedProject,
    module: usize,
    site: ExprId,
    pre: &PreErasure,
    remaining: &mut usize,
) -> Option<Origin> {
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
        || !erases(&target.ret) || target.is_specialization_template()
        || target.generic_instance.is_some()
        || !target.take_params.is_empty() || !target.mutable_params.is_empty()
    {
        return None;
    }
    let [Stmt::Return { value: Some(value), .. }] = target.body.as_ref()?.stmts.as_slice()
    else {
        return None;
    };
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
