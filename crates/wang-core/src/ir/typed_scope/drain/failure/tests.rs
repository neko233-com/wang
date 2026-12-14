use super::*;

const PAIR: &str = include_str!("../../../../../tests/support/typed_unit_scope_failure.wang.txt");

#[test]
fn unit_scope_failure_rejects_stale_pair_permissions_and_wrong_capture_storage() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), PAIR.into())]).unwrap();
    let f = p.async_failure.as_deref().unwrap();
    assert!(f.matches(&p));

    // An observer already delivered to the driver cannot authorize the
    // other Send, a gate closure or a second launch from that invocation.
    for mutate in [
        (|f: &mut AsyncFailure| f.sends.swap(0, 1)) as fn(&mut AsyncFailure),
        |f| f.sends[1].channel = f.sends[0].channel,
        |f| f.root.received.swap(0, 1),
        |f| f.root.args.swap(1, 2),
        |f| f.root.target_args.swap(1, 2),
        |f| f.root.release.swap(0, 1),
        |f| f.root.release[1].channel = f.root.release[0].channel,
        |f| f.sibling.reference = f.worker_ref(),
        |f| f.sibling.gate = f.root.target_args[2],
        |f| f.delivery = f.leaf_delivery.clone(),
        |f| f.call = f.launch(),
    ] {
        let mut changed = (*p).clone();
        mutate(changed.async_failure.as_deref_mut().unwrap());
        assert!(!changed.async_failure.as_deref().unwrap().matches(&changed));
    }

    for key in [f.parent_key(), f.leaf_key()] {
        let mut changed = (*p).clone();
        changed.fallible_task_functions.remove(key);
        assert!(!f.matches(&changed));
        let mut changed = (*p).clone();
        changed.resumable_tasks.get_mut(key).unwrap().sites[0].task_slot = 1;
        assert!(!f.matches(&changed));
        let mut changed = (*p).clone();
        changed.resumable_tasks.get_mut(key).unwrap().slots[0] = ResumeSlot::Channel;
        assert!(!f.matches(&changed));
        let mut detached = (*p).clone();
        detached.async_failure = None;
        let plan = detached.continuation(key).unwrap();
        assert!(!plan.unit_await.as_ref().unwrap().matches(
            &detached,
            &detached.functions[key],
            plan
        ));
    }
}

#[test]
fn unit_scope_failure_binds_both_sends_gate_uses_and_unreachable_references() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), PAIR.into())]).unwrap();
    let f = p.async_failure.as_deref().unwrap();
    let r = &f.root;
    let extra = [
        f.driver_call(),
        f.sibling_ref(),
        f.sibling.gate,
        f.sibling.wait.id,
        f.sibling.wait.channel,
        f.delivery.guard,
        f.leaf_delivery.guard,
        f.panic,
        r.ready.channel,
        r.received[0].channel,
        r.received[1].channel,
        r.release[0].channel,
        r.release[1].channel,
    ];
    for id in f
        .sites()
        .into_iter()
        .chain(f.receivers())
        .chain(extra)
        .chain(r.create)
        .chain(r.stable)
        .chain(r.args)
        .chain(r.target_args)
        .chain(f.parent.args.iter().copied())
        .chain(f.leaf.args.iter().copied())
        .chain(r.checks.iter().flat_map(|s| [s.id, s.channel]))
    {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = Res::Global {
            module: p.entry,
            name: "other".into(),
        };
        assert!(!f.matches(&changed), "unbound expression {id}");
    }

    // The cached execution body and a fresh lowering must both attest
    // the exact same release. Merely accepting its old expression ID
    // would entitle the wrong gate to an otherwise-valid wake.
    let mut changed = (*p).clone();
    let body = changed
        .functions
        .get_mut(f.driver_key())
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let open = body
        .stmts
        .iter_mut()
        .find_map(|stmt| match stmt {
            Stmt::Expr(e) if e.id == f.sibling_release() => Some(e),
            _ => None,
        })
        .unwrap();
    let ExprKind::Call { callee, .. } = &mut open.kind else {
        panic!()
    };
    let ExprKind::Field { base, .. } = &mut callee.kind else {
        panic!()
    };
    base.kind = ExprKind::Ident("gate".into());
    assert!(!f.matches(&changed));
    let mut hidden = (*p).clone();
    hidden.resolutions.push(Res::FnRef {
        module: p.entry,
        name: "unaffected".into(),
    });
    assert!(!f.matches(&hidden));
}
