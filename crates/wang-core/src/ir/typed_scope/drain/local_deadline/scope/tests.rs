use super::*;

const SOURCE: &str =
    include_str!("../../../../../../tests/support/typed_unit_local_deadline_workers.wang.txt");

#[test]
fn unit_local_deadline_scope_refuses_stale_resolutions_and_retagged_service() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let key = format!("m{}::activate", p.entry);
    let d = p.async_local_deadline_for(&key).unwrap();
    assert!(d.matches(&p));
    let s = d.scope().unwrap();
    let plan = p.continuation(&key).unwrap();
    let worker = &p.functions[&key];
    let unit = plan.unit_await.as_ref().unwrap();
    for id in [
        s.service(),
        s.channel(),
        s.report(),
        s.launch(),
        s.worker_ref(),
        s.child_start(),
        s.send(),
        s.receiver(),
        s.operand(),
        s.receive(),
        d.producer(),
        d.operand(),
        d.await_id(),
        d.signals()[0],
    ] {
        let mut stale = (*p).clone();
        stale.resolutions[id as usize] = Res::Global {
            module: p.entry,
            name: "invalid".into(),
        };
        assert!(!d.matches(&stale), "stale resolution {id}");
    }
    for i in 0..8 {
        let mut changed = (*p).clone();
        let proof = changed.async_local_deadline.as_deref_mut().unwrap();
        let Owner::Scoped(scope) = &mut proof.root else {
            panic!()
        };
        match i {
            0 => scope.entry.service = d.producer(),
            1 => scope.entry.reference = s.launch(),
            2 => scope.entry.report = s.channel(),
            3 => scope.entry.received.id = s.send(),
            4 => scope.sent.channel = s.report(),
            5 => scope.operand = s.child_start(),
            6 => scope.start.args.swap(1, 2),
            _ => scope.trace.loops.swap(0, 1),
        }
        assert!(
            !changed
                .async_local_deadline_for(&key)
                .unwrap()
                .matches(&changed),
            "forged scoped proof {i}"
        );
        assert!(!unit.matches(&changed, worker, plan));
    }
}

#[test]
fn unit_local_deadline_scope_rechecks_callback_body_and_order_before_delivery() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let key = format!("m{}::activate", p.entry);
    let d = p.async_local_deadline_for(&key).unwrap();
    let s = d.scope().unwrap();
    let main = p.main_key().unwrap();
    let parent = s.parent_key();
    let mut changed = (*p).clone();
    let ops = &mut changed
        .functions
        .get_mut(parent)
        .unwrap()
        .body
        .as_mut()
        .unwrap()
        .stmts;
    let Stmt::Let { init, .. } = &mut ops[0] else {
        panic!()
    };
    let ExprKind::Call { args, .. } = &mut init.kind else {
        panic!()
    };
    // Keep every ID and the value, change the source of the capture.
    args[0].kind = ExprKind::Int(60000);
    assert!(!d.matches(&changed));
    for (key, i, j) in [
        (parent, 0, 1),
        (main.as_str(), 14, 19),
        (main.as_str(), 15, 16),
        (main.as_str(), 8, 13),
    ] {
        let mut changed = (*p).clone();
        changed
            .functions
            .get_mut(key)
            .unwrap()
            .body
            .as_mut()
            .unwrap()
            .stmts
            .swap(i, j);
        assert!(
            !d.matches(&changed),
            "{key} swapped instructions {i} and {j}"
        );
    }
    let mut changed = (*p).clone();
    changed
        .resumable_tasks
        .get_mut(&key)
        .unwrap()
        .slots
        .swap(1, 2);
    assert!(
        !d.matches(&changed),
        "a scoped worker cannot reuse direct slots"
    );
}
