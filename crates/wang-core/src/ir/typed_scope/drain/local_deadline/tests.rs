use super::*;
const SOURCE: &str =
    include_str!("../../../../../tests/support/typed_unit_local_deadline.wang.txt");

#[test]
fn unit_local_deadline_defends_owned_start_pc_and_receipt_identity() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let key = format!("m{}::activate", p.entry);
    let d = p.async_local_deadline_for(&key).unwrap();
    assert!(d.matches(&p));
    let original = p.continuation(&key).unwrap();
    assert_eq!(original.select_task_slot(ResumePc::FIRST, 0), None);
    let worker = &p.functions[&key];
    let unit = original.unit_await.as_ref().unwrap();
    let delay = original
        .deadline_start
        .as_ref()
        .unwrap()
        .delay(executable_body(&p, worker).unwrap().unwrap())
        .unwrap();
    for id in [
        d.channel(),
        d.producer(),
        delay.id,
        d.await_id(),
        d.operand(),
    ]
    .into_iter()
    .chain(d.signals().iter().copied())
    .chain(d.starts().iter().copied())
    .chain(d.root_joins().iter().copied())
    .chain(d.root_receives().iter().copied())
    {
        let mut stale = (*p).clone();
        stale.resolutions[id as usize] = Res::Global {
            module: p.entry,
            name: "stale".into(),
        };
        assert!(!d.matches(&stale), "stale resolution {id}");
    }
    for i in 0..7 {
        let mut changed = (*p).clone();
        let plan = changed.resumable_tasks.get_mut(&key).unwrap();
        match i {
            0 => plan.sites[0].range = 1..5,
            1 => plan.sites[0].task_slot = 1,
            2 => plan.sites[0].incoming_mask = 1,
            3 => plan.slots[0] = ResumeSlot::Task,
            4 => plan.unit_await.as_mut().unwrap().operand = d.producer(),
            5 => plan.deadline_start.as_mut().unwrap().producer = d.await_id(),
            _ => plan.deadline_start = None,
        }
        assert!(!d.matches(&changed), "forged plan {i}");
    }
    for i in 0..4 {
        let mut changed = (*p).clone();
        let proof = changed.async_local_deadline.as_deref_mut().unwrap();
        let Owner::Direct(root) = &mut proof.root else {
            panic!()
        };
        match i {
            0 => root.starts.swap(0, 2),
            1 => root.joins.swap(0, 1),
            2 => root.receives.swap(1, 2),
            _ => proof.step.signals.swap(0, 1),
        }
        assert!(
            !changed
                .async_local_deadline_for(&key)
                .unwrap()
                .matches(&changed),
            "reordered proof {i}"
        );
        assert!(!unit.matches(&changed, worker, original));
    }
    let mut changed = (*p).clone();
    assert!(changed.fallible_task_functions.remove(&key));
    assert!(!d.matches(&changed));
    let mut changed = (*p).clone();
    changed.async_local_deadline = None;
    assert!(!unit.matches(&changed, worker, original));
}

#[test]
fn unit_local_deadline_compares_cached_with_fresh_worker_and_entry() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let key = format!("m{}::activate", p.entry);
    let d = p.async_local_deadline_for(&key).unwrap();
    let mut changed = (*p).clone();
    let body = changed
        .functions
        .get_mut(&key)
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let Stmt::Let { init, .. } = &mut body.stmts[1] else {
        panic!()
    };
    let ExprKind::Call { args, .. } = &mut init.kind else {
        panic!()
    };
    let ExprKind::Binary { right, .. } = &mut args[0].kind else {
        panic!()
    };
    // Keep every call ID while invalidating the checked source operand.
    right.kind = ExprKind::Int(1);
    assert!(!d.matches(&changed));
    let mut changed = (*p).clone();
    let main = p.main_key().unwrap();
    changed
        .functions
        .get_mut(&main)
        .unwrap()
        .body
        .as_mut()
        .unwrap()
        .stmts
        .swap(5, 7);
    assert!(
        !d.matches(&changed),
        "Receive moved ahead of its matching Join"
    );
}
