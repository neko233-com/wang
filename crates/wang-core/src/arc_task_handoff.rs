//! Private VM Task transport eligibility, independent of failure/Join plans.
use crate::ast::{Expr, ExprKind, StrSeg};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::ir::{executable_body, Call, CallTarget, Statement};
use crate::types::{IntTy, Type};

pub(crate) fn i64_arc(ty: &Type) -> bool {
    matches!(ty, Type::Arc(inner) if **inner == Type::Int(IntTy::I64))
}

pub(crate) fn signature(worker: &FnDef, owners: usize) -> bool {
    matches!(owners, 1 | 2) && worker.params.len() == owners
        && worker.params.iter().all(|(_, ty)| i64_arc(ty))
        && worker.ret == Type::Void && !worker.is_async && !worker.is_extern
        && worker.type_params.is_empty() && worker.generic_instance.is_none()
        && worker.take_params.is_empty() && worker.mutable_params.is_empty()
        && !worker.is_specialization_template() && worker.annotations.is_empty()
}

pub(crate) fn leaf(project: &CheckedProject, worker: &FnDef, owners: usize) -> bool {
    if !signature(worker, owners) {
        return false;
    }
    let Ok(Some(body)) = executable_body(project, worker) else { return false };
    // Check the entire body. This first transport has no user calls,
    // nested work, constructors, assignments or escaped shared-reference values.
    body.instructions.iter().all(|ins| match &ins.op {
        Statement::Return(None) => true,
        Statement::Evaluate(expr) => {
            let Some(plan) = project.resolutions.get(expr.id as usize).and_then(|res| Call::lower(expr, res))
            else { return false };
            matches!(plan.target, CallTarget::Builtin("Io.Print" | "Io.Println" | "Assert" | "AssertEq"))
                && plan.arguments().iter().all(|arg| scalar_read(project, &worker.params, arg))
        }
        _ => false,
    })
}

fn scalar_read(project: &CheckedProject, owners: &[(String, Type)], expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Bool(_) => true,
        ExprKind::Str(parts) => parts.iter().all(|part| matches!(part, StrSeg::Text(_))),
        ExprKind::Call { .. } => {
            let Some(plan) = project.resolutions.get(expr.id as usize).and_then(|res| Call::lower(expr, res))
            else { return false };
            let CallTarget::BuiltinMethod { name: "Get", receiver } = plan.target else { return false };
            plan.arguments().is_empty()
                && matches!(&receiver.kind, ExprKind::Ident(local) if owners.iter().any(|(owner, _)| local == owner))
                && matches!(project.resolutions.get(receiver.id as usize), Some(Res::None))
                && project.types.get(receiver.id as usize).is_some_and(i64_arc)
                && project.types.get(expr.id as usize) == Some(&Type::Int(IntTy::I64))
        }
        _ => false,
    }
}
