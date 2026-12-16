//! Exact same-module erasure provenance. This is not dynamic type inference.
use super::super::{CheckedProject, FnDef, Res, StructDef};
use crate::ast::{Expr, ExprId, ExprKind, Stmt, UnOp};
use crate::ir::{ConstructorPlan, Inputs, Integer};
use crate::types::Type;
use std::collections::{HashMap, HashSet};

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

pub(super) fn erased_array(ty: &Type) -> bool {
    matches!(ty, Type::Array(element) if element.as_ref() == &Type::Any)
}

pub(super) enum ViewReturn {
    Erased,
    FreshArray,
    ReadonlyField,
    FreshMutableField,
}

impl ViewReturn {
    pub(super) fn diagnostic(self) -> &'static str {
        match self {
            Self::Erased => "a synchronous helper returns an erased memview; return a byte copy or scalar",
            Self::FreshArray => "a synchronous helper returns an array with an erased memview; return a byte copy or scalar",
            Self::ReadonlyField => "a synchronous helper returns a readonly field holding an erased memview; return a byte copy or scalar",
            Self::FreshMutableField => "a synchronous helper constructs a mutable field holding an erased memview; return a byte copy or scalar",
        }
    }
}

pub(super) fn opaque_constructor_class(def: &StructDef) -> Option<ViewReturn> {
    if def.is_value
        || !def.type_params.is_empty()
        || def.generic_instance.is_some()
        || !def.implements.is_empty()
        || def.fields.len() > PROOF_STEPS
    {
        return None;
    }

    // The one erased field may be mutable: the exact fresh constructor
    // establishes its initial value, not what any later field read sees.
    // All other fields are still restricted to readonly scalar metadata.
    let mut carrier = None;
    for (name, ty, _) in &def.fields {
        let readonly = def.readonly_fields.contains(name);
        if *ty == Type::Any {
            let field = if readonly {
                ViewReturn::ReadonlyField
            } else {
                ViewReturn::FreshMutableField
            };
            if carrier.replace(field).is_some() {
                return None;
            }
        } else if !readonly
            || !matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_))
        {
            return None;
        }
    }
    carrier
}

fn inert_scalar_initializer(
    types: &[Type], resolutions: &[Res], ty: &Type, expr: &Expr, remaining: &mut usize,
) -> Option<()> {
    if matches!(
        (ty, &expr.kind),
        (Type::Bool, ExprKind::Bool(_))
            | (Type::Int(_), ExprKind::Int(_))
            | (Type::UInt(_), ExprKind::Int(_) | ExprKind::WideInt(_))
            | (Type::Float(_), ExprKind::Float(_))
    ) {
        return Some(());
    }

    // A normal negative signed literal is a checked Neg over one concrete
    // leaf. The existing metadata scan paid for the outer node only.
    // Do not recurse into arbitrary arithmetic, casts, calls, or sign chains.
    let Type::Int(destination) = ty else { return None };
    let Res::Compute { op } = resolutions.get(expr.id as usize)? else { return None };
    let Inputs::Unary(UnOp::Neg, leaf) = op.bind(expr).ok()? else { return None };
    *remaining = remaining.checked_sub(1)?;
    let (ExprKind::Int(raw), Res::None) = (&leaf.kind, resolutions.get(leaf.id as usize)?)
        else { return None };
    let source = match types.get(leaf.id as usize)? {
        Type::Int(width) if width.wrap(*raw) == *raw => *raw,
        Type::LitInt(value) if value == raw => *value,
        _ => return None,
    };
    if source < 0 { return None; }
    let bits = match types.get(expr.id as usize)? {
        Type::Int(width) if op.integer == Some(Integer::Signed(*width)) =>
            width.wrap(source.wrapping_neg()),
        // The checker treats one bare negative literal as a unit: its
        // contextual type can settle to the destination while the checked
        // operation stays untyped and its positive leaf remains signed I64.
        // Compute the mathematical literal, not a narrowing/wrapping Neg.
        Type::Int(width)
            if op.integer.is_none()
                && width == destination
                && types.get(leaf.id as usize) == Some(&Type::Int(crate::types::IntTy::I64)) =>
        {
            source.checked_neg()?
        }
        Type::LitInt(value) if op.integer.is_none() && *value == source.wrapping_neg() => *value,
        _ => return None,
    };
    (destination.wrap(bits) == bits).then_some(())
}

// Record only checked child ids, not cloned input trees or a runtime stamp.
enum OperandOrigin {
    Alias(ExprId),
    Cast(ExprId),
    FreshArray(Box<[ExprId]>),
    FreshClass { owner: String, payload: ExprId, cost: usize },
    SyncCall(Box<[ExprId]>),
}

#[derive(Default)]
pub(super) struct PreErasure {
    raw: HashSet<ExprId>,
    erase_cast: HashSet<ExprId>,
    operands: HashMap<ExprId, OperandOrigin>,
}

impl PreErasure {
    pub(super) fn observe(
        &mut self, expr: &Expr, actual: &Type, opaque_class: bool, alias: Option<ExprId>,
    ) {
        if *actual == Type::MemView {
            self.raw.insert(expr.id);
            return;
        }
        let origin = match &expr.kind {
            ExprKind::Ident(_) if *actual == Type::Any => alias.map(OperandOrigin::Alias),
            ExprKind::Cast { expr: source, .. } if erases(actual) => {
                self.erase_cast.insert(expr.id);
                Some(OperandOrigin::Cast(source.id))
            }
            ExprKind::Array(items) if erased_array(actual) && items.len() < PROOF_STEPS =>
                Some(OperandOrigin::FreshArray(items.iter().map(|item| item.id).collect())),
            ExprKind::Call { args, .. } if (erases(actual) || erased_array(actual) || opaque_class)
                && args.len() < PROOF_STEPS =>
                Some(OperandOrigin::SyncCall(args.iter().map(|arg| arg.id).collect())),
            _ => None,
        };
        if let Some(origin) = origin {
            self.operands.insert(expr.id, origin);
        }
    }

    pub(super) fn observe_constructor(
        &mut self, expr: &Expr, definition: &StructDef, types: &[Type], resolutions: &[Res],
    ) {
        let Some((payload, cost)) = fresh_constructor_payload(expr, definition, types, resolutions)
        else { return };
        self.operands.insert(expr.id, OperandOrigin::FreshClass {
            owner: definition.key.clone(), payload, cost,
        });
    }

    pub(super) fn has_operand_origin(&self, id: ExprId) -> bool {
        self.raw.contains(&id) || self.operands.contains_key(&id)
    }

    pub(super) fn proven_async_operand(&self, project: &CheckedProject, module: usize, id: ExprId) -> bool {
        let mut remaining = PROOF_STEPS;
        self.proven_operand(project, module, id, true, &mut remaining).is_some()
    }

    fn proven_operand(
        &self, project: &CheckedProject, module: usize, id: ExprId,
        aggregate: bool, remaining: &mut usize,
    ) -> Option<()> {
        *remaining = remaining.checked_sub(1)?;
        if self.raw.contains(&id) {
            return Some(());
        }
        match self.operands.get(&id)? {
            OperandOrigin::Alias(source) => {
                // An immutable Any slot identity is stable; a mutable array
                // or class contained by it is not. Only forward raw views.
                self.proven_operand(project, module, *source, false, remaining)
            }
            OperandOrigin::Cast(source) =>
                self.proven_operand(project, module, *source, aggregate, remaining),
            OperandOrigin::FreshArray(items) if aggregate => {
                if items.len() > *remaining { return None; }
                items.iter().any(|&item| self.proven_operand(project, module, item, true, remaining).is_some())
                    .then_some(())
            }
            OperandOrigin::FreshClass { owner, payload, cost } if aggregate => {
                let Some(Res::StructCtor { key }) = project.resolutions.get(id as usize) else { return None };
                let exact_type = matches!(project.types.get(id as usize),
                    Some(Type::Struct(actual)) if actual == key)
                    || project.types.get(id as usize) == Some(&Type::Any);
                if key != owner || !exact_type
                    || project.types.get(*payload as usize) != Some(&Type::Any)
                {
                    return None;
                }
                *remaining = remaining.checked_sub(*cost)?;
                self.proven_operand(project, module, *payload, false, remaining)
            }
            OperandOrigin::SyncCall(args) => {
                let target = exact_target(project, module, id, remaining)?;
                if erases(&target.ret) {
                    let value = erased_return(project, target, remaining)?;
                    match expression(project, module, value, target.params.as_slice(), self, remaining)? {
                        Origin::Raw => Some(()),
                        Origin::Param(index) =>
                            self.proven_operand(project, module, *args.get(index)?, false, remaining),
                    }
                } else if aggregate {
                    self.known_view_target(project, module, target, remaining).map(|_| ())
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub(super) fn known_view_return(
        &self, project: &CheckedProject, module: usize, site: ExprId,
    ) -> Option<ViewReturn> {
        let mut remaining = PROOF_STEPS;
        let target = exact_target(project, module, site, &mut remaining)?;
        self.known_view_target(project, module, target, &mut remaining)
    }

    fn known_view_target(
        &self, project: &CheckedProject, module: usize, target: &FnDef, remaining: &mut usize,
    ) -> Option<ViewReturn> {
        if erased_array(&target.ret) {
            let literal = direct_return(target)?;
            let ExprKind::Array(items) = &literal.kind else { return None };
            if !erased_array(project.types.get(literal.id as usize)?) {
                return None;
            }
            // Charge the literal and bound the entire scan up front. A
            // positive result identifies an actual Raw element, never an
            // unknown or caller-dependent erased parameter. No aggregate
            // aliases, nesting, or subsequent reads are followed.
            *remaining = remaining.checked_sub(1)?;
            if items.len() > *remaining {
                return None;
            }
            return items.iter().any(|item| matches!(
                expression(project, module, item, target.params.as_slice(), self, remaining),
                Some(Origin::Raw)
            )).then_some(ViewReturn::FreshArray);
        }
        let (value, carrier) = match &target.ret {
            Type::Struct(key) => {
                let definition = project.structs.get(key)?;
                if definition.module != module {
                    return None;
                }
                let carrier = opaque_constructor_class(definition)?;
                let (body, local) = return_with_alias(project, target, remaining)?;
                let plan = ConstructorPlan::lower(project, body).ok()?;
                if plan.definition.key != *key {
                    return None;
                }
                // Charge the bounded constructor scan before walking its
                // lowered initializers, which match names, not source order.
                *remaining = remaining.checked_sub(plan.definition.fields.len().saturating_sub(1))?;
                let mut erased_operand = None;
                for field in plan.initializers() {
                    let field = field.ok()?;
                    if *field.ty == Type::Any {
                        if erased_operand.replace(field.expression).is_some() {
                            return None;
                        }
                    } else {
                        inert_scalar_initializer(
                            &project.types, &project.resolutions, field.ty, field.expression, remaining,
                        )?;
                    }
                }
                let value = alias_operand(project, erased_operand?, local)?;
                (value, carrier)
            }
            ty if erases(ty) => (erased_return(project, target, remaining)?, ViewReturn::Erased),
            _ => return None,
        };
        matches!(
            expression(project, module, value, target.params.as_slice(), self, remaining),
            Some(Origin::Raw)
        ).then_some(carrier)
    }
}

/// The checker just resolved this constructor and contextualized every
/// initializer. Match against the single nominal definition by checked
/// field name (not source position); other fields cannot call or mutate.
fn fresh_constructor_payload(
    expr: &Expr, definition: &StructDef, types: &[Type], resolutions: &[Res],
) -> Option<(ExprId, usize)> {
    opaque_constructor_class(definition)?;
    let ExprKind::StructLit { fields, .. } = &expr.kind else { return None };
    let Res::StructCtor { key } = resolutions.get(expr.id as usize)? else { return None };
    if key != &definition.key || fields.len() != definition.fields.len() {
        return None;
    }
    let mut remaining = PROOF_STEPS.checked_sub(fields.len().saturating_sub(1))?;
    let mut payload = None;
    for (name, ty, _) in &definition.fields {
        let mut matches = fields.iter().filter(|(field, _)| field == name);
        let (_, init) = matches.next()?;
        if matches.next().is_some() || types.get(init.id as usize) != Some(ty) {
            return None;
        }
        if *ty == Type::Any {
            if payload.replace(init.id).is_some() {
                return None;
            }
        } else {
            inert_scalar_initializer(types, resolutions, ty, init, &mut remaining)?;
        }
    }
    Some((payload?, PROOF_STEPS - remaining))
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
