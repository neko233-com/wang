use super::*;
use crate::ir::ResumeEdge;

const SOURCE: &str =
    include_str!("../../../../../tests/support/typed_unit_branch_scope_race.wang.txt");

#[test]
fn unit_select_scope_rechecks_all_effects_and_rejects_equal_masks_with_the_wrong_owner() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let s = p.async_select_scope.as_deref().unwrap();
    let plan = p.continuation(s.child_key()).unwrap();
    assert!(s.matches(&p));
    for id in s.sites() {
        assert_eq!(p.async_select_scope_site(id), Some(s));
    }
    for id in s
        .sites()
        .into_iter()
        .chain(s.gates())
        .chain([s.worker_ref(), s.receiver(), s.seed_operand()])
        .chain(s.child.args.iter().copied())
    {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = Res::Global {
            module: p.entry,
            name: "wrong".into(),
        };
        assert!(!s.matches(&changed), "accepted a substituted effect {id}");
    }
    let mut wrong = (*p).clone();
    let alternate = wrong.resumable_tasks.get_mut(s.child_key()).unwrap();
    let ResumeEdge::Select {
        on_true, on_false, ..
    } = &mut alternate.sites[0].edge
    else {
        panic!()
    };
    std::mem::swap(on_true, on_false);
    assert_eq!(alternate.packed_targets(), plan.packed_targets());
    assert_eq!(alternate.packed_edges(), plan.packed_edges());
    assert!(!s.matches(&wrong));
    let mut missing = (*p).clone();
    missing.async_select_scope = None;
    assert!(!plan.unit_await.as_ref().unwrap().matches(
        &missing,
        &missing.functions[s.child_key()],
        plan
    ));
    let mut unsafe_helper = (*p).clone();
    unsafe_helper
        .fallible_task_functions
        .remove(&format!("m{}::arm", p.entry));
    assert!(!s.matches(&unsafe_helper));
    let mut stale = (*p).clone();
    let scope = stale.async_select_scope.as_deref_mut().unwrap();
    scope.root.waiters.swap(1, 2);
    assert!(!stale.async_select_scope.as_deref().unwrap().matches(&stale));
}

#[test]
fn unit_select_scope_detects_stale_seed_and_unlowered_mutation_after_cache_fill() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let key = p.main_key().unwrap();
    let s = p.async_select_scope.as_deref().unwrap();
    assert!(s.matches(&p));
    for mutation in [0, 1, 2] {
        let mut changed = (*p).clone();
        let body = changed
            .functions
            .get_mut(&key)
            .unwrap()
            .body
            .as_mut()
            .unwrap();
        let Stmt::For { body, .. } = &mut body.stmts[0] else {
            panic!()
        };
        let mut found = false;
        for stmt in &mut body.stmts {
            match stmt {
                Stmt::Let { mutable, name, .. } if mutation == 0 && name == "children" => {
                    *mutable = true;
                    found = true
                }
                Stmt::Expr(e) if mutation == 1 && e.id == s.seed() => {
                    let ExprKind::Call { args, .. } = &mut e.kind else {
                        panic!()
                    };
                    args[0].kind = ExprKind::Ident("l".into());
                    found = true;
                }
                Stmt::Let { name, init, .. } if mutation == 2 && name == "selected" => {
                    init.kind = ExprKind::Ident("gr".into());
                    found = true
                }
                _ => {}
            }
        }
        assert!(found);
        assert!(!s.matches(&changed));
    }
}
