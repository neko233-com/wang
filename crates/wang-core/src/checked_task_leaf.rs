//! Shared entry eligibility for checked linked and unlinked Task leaves.
//! This grammar never substitutes for the existing checked cleanup proof.
use crate::ast::{Expr, ExprKind, StrSeg};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::ir::{executable_body, Body, Call, CallTarget, Statement};
use crate::types::{IntTy, Type};

pub(crate) fn check(project: &CheckedProject, worker: &FnDef) -> bool {
    if worker.ret != Type::Void || !worker.params.is_empty() || worker.is_async
        || worker.is_extern || worker.is_specialization_template()
        || !worker.type_params.is_empty() || worker.generic_instance.is_some()
    {
        return false;
    }
    let Ok(Some(body)) = executable_body(project, worker) else { return false };
    let mut failure_site = false;
    block(project, body, &mut failure_site) && failure_site
        && crate::scoped_failure::checks_leaf_cleanup(project, worker)
}

fn block(project: &CheckedProject, body: &Body, failure_site: &mut bool) -> bool {
    // Admission intentionally visits the entire body; unreachable unchecked
    // syntax is not a way to opt a different ordinary body into this subset.
    body.instructions.iter().all(|instruction| match &instruction.op {
        Statement::Bind { init, .. } => {
            scalar(project, init)
                || (matches!(&project.types[init.id as usize], Type::Arc(inner) if **inner == Type::Int(IntTy::I64))
                    && matches!(builtin(project, init), Some(("Arc.New", [arg])) if scalar(project, arg)))
        }
        Statement::Evaluate(expr) => match builtin(project, expr) {
            Some(("Panic", [text])) if literal_text(text) => {
                *failure_site = true;
                true
            }
            Some(("Assert", [flag])) if project.types[flag.id as usize] == Type::Bool && scalar(project, flag) => {
                *failure_site = true;
                true
            }
            Some(("Io.Println" | "Io.Print", [text])) => literal_text(text),
            _ => false,
        },
        Statement::Return(None) => true,
        Statement::Branch { condition, if_true, if_false } => {
            project.types[condition.id as usize] == Type::Bool && scalar(project, condition)
                && block(project, if_true, failure_site)
                && if_false.as_ref().is_none_or(|body| block(project, body, failure_site))
        }
        Statement::Scope(body) => block(project, body, failure_site),
        _ => false,
    })
}

fn scalar(project: &CheckedProject, e: &Expr) -> bool {
    let ty = &project.types[e.id as usize];
    matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::LitInt(_))
        && match &e.kind {
            ExprKind::Bool(_) | ExprKind::Int(_) | ExprKind::WideInt(_) => true,
            ExprKind::Ident(_) => matches!(project.resolutions[e.id as usize], Res::None),
            _ => false,
        }
}

fn literal_text(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Str(parts) if parts.iter().all(|part| matches!(part, StrSeg::Text(_))))
}

fn builtin<'a>(project: &'a CheckedProject, e: &'a Expr) -> Option<(&'a str, &'a [Expr])> {
    let call = Call::lower(e, project.resolutions.get(e.id as usize)?)?;
    match call.target {
        CallTarget::Builtin(name) => Some((name, call.arguments())),
        _ => None,
    }
}
