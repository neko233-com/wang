//! Shared entry eligibility for checked linked and unlinked Task leaves.
//! This grammar never substitutes for the existing checked cleanup proof.
use crate::ast::{Expr, ExprKind, StrSeg};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::ir::{executable_body, Body, Call, CallTarget, Statement};
use crate::types::{IntTy, Type};

pub(crate) fn check(project: &CheckedProject, worker: &FnDef) -> bool {
    let shape = match worker.params.as_slice() {
        [] => true,
        [(_, Type::Bool)] => worker.mutable_params.is_empty() && worker.take_params.is_empty(),
        _ => false,
    };
    if worker.ret != Type::Void || !shape || worker.is_async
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checker::CheckedTaskLeafLink;

    #[test]
    fn checked_task_leaf_binds_exact_bool_operand_and_keeps_other_sites_legacy() {
        let source = r#"
            fn guarded(enabled: bool) { Assert(enabled); }
            fn numeric(enabled: int32) { Assert(false); }
            fn nullary() { Assert(false); }
            fn computed() -> bool { return true; }
            fn main() {
                let immutable: bool = false;
                var changing: bool = false;
                let number: int32 = 1;
                let direct = Task.Launch(guarded, immutable);
                let linked = Task.LaunchScoped(guarded, true);
                let legacy_mutable = Task.Launch(guarded, changing);
                let legacy_computed = Task.Launch(guarded, computed());
                let legacy_number = Task.Launch(numeric, number);
                let old = Task.Launch(nullary);
            }
        "#;
        let checked = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap();
        let main = checked.functions.get(&checked.main_key().unwrap()).unwrap();
        let body = executable_body(&checked, main).unwrap().unwrap();
        let launch = |label: &str| {
            body.instructions.iter().find_map(|instruction| match &instruction.op {
                Statement::Bind { name, init } if name == label => Some(init),
                _ => None,
            }).expect("checked fixture launch")
        };
        let direct = launch("direct");
        let direct_args = Call::lower(direct, &checked.resolutions[direct.id as usize]).unwrap().arguments();
        let linked = launch("linked");
        let linked_args = Call::lower(linked, &checked.resolutions[linked.id as usize]).unwrap().arguments();
        let old = launch("old");
        let old_args = Call::lower(old, &checked.resolutions[old.id as usize]).unwrap().arguments();
        assert_eq!(checked.checked_task_leaf_call(direct.id, "Task.Launch", direct_args),
            Some(("m0::guarded", CheckedTaskLeafLink::Unlinked)));
        assert_eq!(checked.checked_task_leaf_call(linked.id, "Task.LaunchScoped", linked_args),
            Some(("m0::guarded", CheckedTaskLeafLink::Linked)));
        assert_eq!(checked.checked_task_leaf_call(old.id, "Task.Launch", old_args),
            Some(("m0::nullary", CheckedTaskLeafLink::Unlinked)));
        assert!(checked.checked_task_leaf_call(direct.id, "Task.LaunchScoped", direct_args).is_none());
        assert!(checked.checked_task_leaf_call(direct.id, "Task.Launch", linked_args).is_none());
        // Keep the direct target exact but use another real Bool expression ID.
        let wrong_capture = [direct_args[0].clone(), linked_args[1].clone()];
        assert!(checked.checked_task_leaf_call(direct.id, "Task.Launch", &wrong_capture).is_none());
        for label in ["legacy_mutable", "legacy_computed", "legacy_number"] {
            assert!(checked.checked_task_leaf(launch(label).id).is_none());
        }
        assert!(checked.has_nullary_checked_task_leaf(CheckedTaskLeafLink::Unlinked));
        assert!(!checked.has_nullary_checked_task_leaf(CheckedTaskLeafLink::Linked));
    }
}
