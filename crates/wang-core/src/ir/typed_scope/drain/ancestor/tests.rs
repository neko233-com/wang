use super::*;

const SOURCE: &str =
    include_str!("../../../../../tests/support/typed_unit_scope_ancestor.wang.txt");

#[test]
fn unit_scope_ancestor_requires_the_original_owner_path_and_slot_zero_only() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let a = p.async_ancestor.as_deref().unwrap();
    assert!(a.matches(&p));
    assert!(a.matches_delivery(a.send(), a.path.send.channel, a.start()));
    assert!(!a.matches_delivery(a.self_send(), a.path.send.channel, a.start()));
    assert!(!a.matches_delivery(a.send(), a.path.own.channel, a.start()));
    assert!(!a.matches_delivery(a.send(), a.path.send.channel, a.launch()));
    assert!(!p.owns_nested_worker(a.child_key()));
    assert!(!p.owns_resumed_start(a.start(), a.child_key(), &[a.await_id()]));

    for mutate in [
        (|a: &mut AsyncAncestor| a.path.root.args.swap(2, 3)) as fn(&mut AsyncAncestor),
        |a| a.path.root.publish = a.path.send.clone(),
        |a| a.path.own = a.path.root.received.clone(),
        |a| a.path.start.args.swap(0, 1),
        |a| a.path.root.checks.swap(0, 1),
        |a| a.tail.join.channel = a.operand(),
        |a| a.tail.delivery.site.operand = a.join_receiver(),
        |a| a.tail.answers.swap(0, 1),
        |a| a.path.call = a.start(),
    ] {
        let mut changed = (*p).clone();
        mutate(changed.async_ancestor.as_deref_mut().unwrap());
        assert!(!changed.async_ancestor.as_deref().unwrap().matches(&changed));
    }
    let mut detached = (*p).clone();
    detached.async_ancestor = None;
    let plan = detached.continuation(a.child_key()).unwrap();
    assert!(!plan.unit_await.as_ref().unwrap().matches(
        &detached,
        &detached.functions[a.child_key()],
        plan
    ));
    let mut changed = (*p).clone();
    changed
        .resumable_tasks
        .get_mut(a.child_key())
        .unwrap()
        .sites[0]
        .task_slot = 1;
    assert!(!a.matches(&changed));
    let mut changed = (*p).clone();
    changed
        .resumable_tasks
        .get_mut(a.child_key())
        .unwrap()
        .slots[1] = ResumeSlot::Scalar;
    assert!(!a.matches(&changed));
    let mut changed = (*p).clone();
    changed.fallible_task_functions.remove(a.child_key());
    assert!(!a.matches(&changed));
}

#[test]
fn unit_scope_ancestor_reproves_sync_receiver_and_effects_from_both_bodies() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let a = p.async_ancestor.as_deref().unwrap();
    let r = &a.path.root;
    let other = [
        a.driver_call(),
        a.await_id(),
        a.operand(),
        a.join_receiver(),
        a.path.own.channel,
        a.path.send.channel,
        r.publish.channel,
        r.handle,
        r.received.channel,
        r.answer.channel,
        a.tail.delivery.guard,
    ];
    for id in a
        .sites()
        .into_iter()
        .chain(other)
        .chain(r.stable)
        .chain(r.create)
        .chain(r.args)
        .chain(a.path.start.args.iter().copied())
        .chain(a.tail.condition)
        .chain(
            r.checks
                .iter()
                .chain(&a.tail.answers)
                .flat_map(|s| [s.id, s.channel]),
        )
    {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = Res::Global {
            module: p.entry,
            name: "other".into(),
        };
        assert!(!a.matches(&changed), "stale resolution {id}");
    }

    let mut changed = (*p).clone();
    let body = changed
        .functions
        .get_mut(a.child_key())
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let Stmt::Let { init, .. } = &mut body.stmts[2] else {
        panic!()
    };
    let ExprKind::Call { callee, .. } = &mut init.kind else {
        panic!()
    };
    let ExprKind::Field { base, .. } = &mut callee.kind else {
        panic!()
    };
    base.kind = ExprKind::Ident("ready".into());
    assert!(!a.matches(&changed));

    let mut hidden = (*p).clone();
    hidden.resolutions.push(Res::FnRef {
        module: p.entry,
        name: "ancestor_parent".into(),
    });
    assert!(!a.matches(&hidden));
}
