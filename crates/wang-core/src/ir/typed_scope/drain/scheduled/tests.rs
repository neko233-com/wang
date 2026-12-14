use super::*;
const SOURCE: &str =
    include_str!("../../../../../tests/support/typed_unit_scheduled_workers.wang.txt");

#[test]
fn unit_range_scheduled_preserves_exact_entry_roles_and_budget_order() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let s = p.async_scheduled.as_deref().unwrap();
    let plan = p.continuation(s.child_key()).unwrap();
    assert!(s.matches(&p));
    assert!(plan.is_scheduled_unit_range());
    for (budget, slot) in [(3, 2), (2, 2), (1, 1), (0, 1)] {
        assert_eq!(plan.select_task_slot(plan.sites[1].pc, budget), Some(slot));
    }
    for id in [s.launch(), s.root_start(), s.child_start()]
        .into_iter()
        .chain(s.root.args)
        .chain(s.inherited.args.iter().copied())
        .chain(s.root.direct.args.iter().copied())
        .chain(s.targets())
        .chain(s.ready_receives())
        .chain(s.root.jobs.iter().flat_map(|j| j.args))
    {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = Res::Global {
            module: p.entry,
            name: "stale".into(),
        };
        assert!(!s.matches(&changed), "stale owner or capture {id}");
    }
    let mut missing = (*p).clone();
    missing.async_scheduled = None;
    assert!(!plan.unit_await.as_ref().unwrap().matches(
        &missing,
        &missing.functions[s.child_key()],
        plan
    ));
    for i in 0..7 {
        let mut changed = (*p).clone();
        let edge = changed.async_scheduled.as_deref_mut().unwrap();
        match i {
            0 => edge.root.jobs.swap(2, 4),
            1 => edge.root.ready.swap(3, 4),
            2 => edge.root.args.swap(2, 3),
            3 => edge.inherited.args.swap(1, 2),
            4 => edge.root.direct.args.swap(1, 2),
            5 => std::mem::swap(&mut edge.root.direct.id, &mut edge.inherited.id),
            _ => edge.root.launch = edge.child_start(),
        }
        assert!(
            !changed
                .async_scheduled
                .as_deref()
                .unwrap()
                .matches(&changed),
            "accepted stale edge {i}"
        );
    }
}

#[test]
fn unit_range_scheduled_rechecks_fresh_receiver_and_parent_effects() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let s = p.async_scheduled.as_deref().unwrap();
    let main = p.main_key().unwrap();
    for i in 0..7 {
        let mut changed = (*p).clone();
        let key = if i == 6 {
            s.parent_key()
        } else {
            main.as_str()
        };
        let stmts = &mut changed
            .functions
            .get_mut(key)
            .unwrap()
            .body
            .as_mut()
            .unwrap()
            .stmts;
        match i {
            0 => stmts.swap(36, 37), // late release before the independence probe
            1 => stmts.swap(25, 28), // ordered root joins
            2 => stmts.swap(15, 17), // stale release path, same call shape
            3 => {
                let Stmt::Let { mutable, .. } = &mut stmts[32] else {
                    panic!()
                };
                *mutable = true;
            }
            4 => {
                let Stmt::Let { init, .. } = &mut stmts[32] else {
                    panic!()
                };
                let ExprKind::Call { args, .. } = &mut init.kind else {
                    panic!()
                };
                args.swap(2, 3);
            }
            5 => {
                let Stmt::Expr(e) = &mut stmts[31] else {
                    panic!()
                };
                e.id = s.ready_receives()[0];
            }
            _ => {
                let Stmt::Expr(e) = &mut stmts[0] else {
                    panic!()
                };
                let ExprKind::Call { args, .. } = &mut e.kind else {
                    panic!()
                };
                args.swap(1, 2);
            }
        }
        assert!(!s.matches(&changed), "accepted stale source {i}");
    }
    let mut fake = (*p).clone();
    let plan = fake.resumable_tasks.get_mut(s.child_key()).unwrap();
    plan.sites[1].alternate_task.as_mut().unwrap().iterations = 0b1010;
    assert!(!s.matches(&fake));
}
