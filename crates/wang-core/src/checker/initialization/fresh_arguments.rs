//! One immediate, source-owned interface argument in a cold invocation.
use super::{CheckedProject, StructDef};
use crate::ast::{Expr, ExprKind};
use crate::ir::ConstructorPlan;
use crate::Type;

pub(super) fn class_for<'a>(
    project: &'a CheckedProject,
    operand: &Expr,
    interface: &str,
) -> Option<&'a StructDef> {
    if !matches!(project.types.get(operand.id as usize), Some(Type::Struct(key)) if key == interface)
        || !project.interfaces.contains_key(interface)
    {
        return None;
    }

    // ConstructorPlan authenticates the resolved class, not the coerced
    // expression's interface type or the class name written in source.
    let plan = ConstructorPlan::lower(project, operand).ok()?;
    let class = plan.definition;
    if class.is_value
        || !class.type_params.is_empty()
        || class.generic_instance.is_some()
        || !class.annotations.is_empty()
        || !class.implements.iter().any(|key| key == interface)
        || class.fields.iter().any(|(_, _, annotations)| !annotations.is_empty())
    {
        return None;
    }
    for field in plan.initializers() {
        let field = field.ok()?;
        if project.types.get(field.expression.id as usize) != Some(field.ty)
            || !matches!(
                (&field.expression.kind, field.ty),
                (ExprKind::Bool(_), Type::Bool)
                    | (ExprKind::Int(_), Type::Int(_) | Type::UInt(_))
            )
        {
            return None;
        }
    }
    // This proves only the class of one operand. It neither runs the
    // constructor nor grants permission to call this implementation.
    project.structs.get(class.key.as_str())
}
