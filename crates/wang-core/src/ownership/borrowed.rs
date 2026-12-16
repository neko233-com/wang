//! Intra-procedural provenance and known escape sinks for tracked inputs.
//! Only transparent value flow and the listed intrinsic operations are
//! recognized. Do not infer call/heap effects from spelling alone.

use super::State;
use crate::ast::{Expr, ExprKind};
use crate::checker::{CheckedProject, Res};
use crate::types::Type;

pub(super) fn is_reference_type(project: &CheckedProject, ty: &Type) -> bool {
    match ty {
        Type::Struct(key) => !project.structs.get(key).is_some_and(|def| def.is_value),
        Type::Array(_)
        | Type::List(_)
        | Type::Map(_, _)
        | Type::Set(_)
        | Type::Queue(_)
        | Type::ReadOnlyList(_)
        | Type::ReadOnlyMap(_, _)
        | Type::ReadOnlySet(_)
        | Type::Json
        | Type::Bytes
        | Type::MemView => true,
        _ => false,
    }
}

fn expression_type<'a>(project: &'a CheckedProject, expr: &Expr) -> Option<&'a Type> {
    project.types.get(expr.id as usize)
}

// These resolved methods allocate a fresh container but copy element handles.
// Do not derive the element from the expression result: it may be erased
// to any, and even [int32] has a reference-typed array shell.
pub(super) fn shallow_snapshot_retains_elements(
    project: &CheckedProject, receiver: &Type, name: &str,
) -> bool {
    let element = match (receiver, name) {
        (Type::Map(key, _) | Type::ReadOnlyMap(key, _), "Keys") => key,
        (Type::Map(_, value) | Type::ReadOnlyMap(_, value), "Values") => value,
        (Type::Set(value) | Type::ReadOnlySet(value), "Values") => value,
        (Type::Array(value) | Type::List(value) | Type::ReadOnlyList(value), "Where") => value,
        _ => return false,
    };
    element_may_alias(project, element)
}

fn element_may_alias(project: &CheckedProject, element: &Type) -> bool {
    is_reference_type(project, element) || matches!(element, Type::Any | Type::TypeParam)
}

/// A checked First chooses an existing element, with or without a predicate.
/// Check the receiver's declared element type even when the result is erased.
pub(super) fn first_retains_element(project: &CheckedProject, receiver: &Type, name: &str) -> bool {
    name == "First" && matches!(
        receiver,
        Type::Array(element) | Type::List(element) | Type::ReadOnlyList(element)
            if element_may_alias(project, element)
    )
}

/// Removing a vector slot transfers its stored value, not the lifetime of
/// data the value refers to. The writable shell need not itself be borrowed.
pub(super) fn sequence_removal_retains_element(
    project: &CheckedProject, receiver: &Type, name: &str,
) -> bool {
    matches!(name, "Pop" | "Remove") && matches!(
        receiver,
        Type::Array(element) | Type::List(element) if element_may_alias(project, element)
    )
}

pub(super) fn retains_input(project: &CheckedProject, state: &State, expr: &Expr) -> bool {
    // Reading a scalar from a borrowed object is a copy, not an escaping
    // reference. Any/TypeParam can preserve provenance from a known root,
    // but neither is used to seed an unknown parameter as borrowed.
    if !expression_type(project, expr).is_some_and(|ty| {
        is_reference_type(project, ty) || matches!(ty, Type::Any | Type::TypeParam)
    }) {
        return false;
    }
    let carries = |value| retains_input(project, state, value);
    match &expr.kind {
        ExprKind::Ident(name) => state.binding(name).is_some_and(|binding| binding.borrowed),
        ExprKind::Cast { expr, .. } | ExprKind::Field { base: expr, .. } => carries(expr),
        ExprKind::Index { base, .. } => carries(base),
        ExprKind::Match { arms, .. } => arms.iter().any(|arm| carries(&arm.result)),
        ExprKind::Array(items) => items.iter().any(carries),
        ExprKind::StructLit { fields, .. } => fields.iter().any(|(_, value)| carries(value)),
        ExprKind::Call { callee, args } => {
            let Some(Res::Method { name }) = project.resolutions.get(expr.id as usize) else {
                return false;
            };
            let ExprKind::Field { base, .. } = &callee.kind else {
                return false;
            };
            match (expression_type(project, base), name.as_str()) {
                (Some(receiver), name)
                    if shallow_snapshot_retains_elements(project, receiver, name)
                        || first_retains_element(project, receiver, name)
                        || sequence_removal_retains_element(project, receiver, name) =>
                {
                    carries(base)
                }
                (Some(Type::Bytes), "View")
                | (Some(Type::MemView), "Sub")
                | (Some(Type::Array(_) | Type::List(_) | Type::ReadOnlyList(_)), "Get")
                | (Some(Type::Queue(_)), "Peek")
                | (Some(Type::Map(_, _) | Type::ReadOnlyMap(_, _) | Type::Json), "Get") => {
                    carries(base)
                }
                (Some(Type::Map(_, _) | Type::ReadOnlyMap(_, _)), "GetOr") => {
                    carries(base) || args.get(1).is_some_and(carries)
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// Even a field of a local receiver is a heap store; this pass does not
/// attempt to prove that the receiving object itself cannot escape.
pub(super) fn is_persistent_destination(project: &CheckedProject, target: &Expr) -> bool {
    matches!(
        &target.kind,
        ExprKind::Field { .. } | ExprKind::Index { .. }
    ) || matches!(
        project.resolutions.get(target.id as usize),
        Some(Res::Global { .. })
    )
}

/// Which arguments the checked runtime operation retains. Unknown calls
/// and methods with the same spelling on user classes do not use this table.
pub(super) fn retaining_arguments<'a>(
    project: &CheckedProject,
    call: &Expr,
    callee: &Expr,
    args: &'a [Expr],
) -> &'a [Expr] {
    let Some(Res::Method { name }) = project.resolutions.get(call.id as usize) else {
        return &[];
    };
    let ExprKind::Field { base, .. } = &callee.kind else {
        return &[];
    };
    match (expression_type(project, base), name.as_str()) {
        (Some(Type::Array(_) | Type::List(_) | Type::Json), "Push")
        | (Some(Type::Queue(_)), "Push" | "Enqueue")
        | (Some(Type::Set(_)), "Add") => args.get(..1).unwrap_or_default(),
        (Some(Type::Array(_) | Type::List(_)), "Set" | "Insert")
        | (Some(Type::Json), "Set" | "Put") => args.get(1..2).unwrap_or_default(),
        (Some(Type::Map(_, _)), "Set") => args.get(..2).unwrap_or_default(),
        _ => &[],
    }
}
