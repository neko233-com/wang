use super::*;
use crate::ir::{ContinuationPlan, ResumeEdge};

const DRAIN: &str = include_str!("../../../../tests/support/typed_unit_scope_drain.wang.txt");

#[test]
fn unit_scope_drain_reproves_exclusive_bindings_and_the_executable_cache() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), DRAIN.into())]).unwrap();
    let d = p.async_drain.as_deref().unwrap();
    assert!(d.matches(&p));

    // The three channels have the same type. A stale resolution at
    // *either* end is not permission to release another root channel.
    let r = &d.root;
    let ids = [
        r.empty,
        r.joined,
        r.target,
        r.ready.id,
        r.ready.channel,
        r.launch,
        r.received.id,
        r.received.channel,
        r.release.id,
        r.release.channel,
        d.parent.id,
        d.delivery.guard,
        d.leaf.id,
        d.announcement.id,
        d.announcement.channel,
        d.leaf_delivery.guard,
    ];
    for id in ids
        .into_iter()
        .chain(r.create)
        .chain(r.target_args)
        .chain(r.args)
        .chain(d.parent.args.iter().copied())
        .chain(d.leaf.args.iter().copied())
    {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = Res::Global {
            module: p.entry,
            name: "substituted".into(),
        };
        assert!(!d.matches(&changed), "accepted corrupt edge {id}");
    }

    // The old executable cache is still shared after a project clone.
    // A newly substituted source argument at the *same* ID must fail.
    let mut changed = (*p).clone();
    let worker = changed.functions.get_mut(d.parent_key()).unwrap();
    let Stmt::If { then_block, .. } = &mut worker.body.as_mut().unwrap().stmts[2] else {
        panic!()
    };
    let Stmt::Expr(start) = &mut then_block.stmts[0] else {
        panic!()
    };
    let ExprKind::Call { args, .. } = &mut start.kind else {
        panic!()
    };
    assert_eq!(args[0].id, d.leaf.args[0]);
    args[0].kind = ExprKind::Ident("started".into());
    assert!(!d.matches(&changed));

    for corrupt in [
        (|d: &mut AsyncDrain| d.root.received = d.root.ready.clone()) as fn(&mut AsyncDrain),
        |d| d.root.target_args.swap(1, 2),
        |d| d.root.args.swap(1, 2),
        |d| d.parent.args.swap(0, 1),
        |d| d.leaf.args[0] = d.operand(),
        |d| d.delivery.site = d.leaf_delivery.site.clone(),
        |d| d.announcement = d.root.release.clone(),
    ] {
        let mut changed = (*p).clone();
        let edge = changed.async_drain.as_deref_mut().unwrap();
        corrupt(edge);
        // Re-check the corrupted *stored* proof, not the pristine original.
        assert!(!changed.async_drain.as_deref().unwrap().matches(&changed));
    }
}

#[test]
fn unit_scope_drain_refuses_wrong_pc_owner_slot_masks_or_unproved_cleanup() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), DRAIN.into())]).unwrap();
    let d = p.async_drain.as_deref().unwrap();
    let b3 = include_str!("../../../../tests/support/typed_unit_sequence_limit.wang.txt");
    let full =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), b3.into())]).unwrap();
    let maximum = full
        .continuation(&format!("m{}::maximum", full.entry))
        .unwrap();
    assert!(maximum.is_single_target_sequence());
    assert!(!maximum.requires_nested_drain());
    let second = maximum.sites[1].pc;
    for key in [d.parent_key(), d.leaf_key()] {
        assert!(p.continuation(key).unwrap().requires_nested_drain());
        assert!(!p.continuation(key).unwrap().is_single_target_sequence());
        let mut wrong = (*p).clone();
        wrong.resumable_tasks.get_mut(key).unwrap().sites[0].pc = second;
        assert!(!d.matches(&wrong));
        let mut missing = (*p).clone();
        missing.fallible_task_functions.remove(key);
        assert!(!d.matches(&missing));
        let mut detached = (*p).clone();
        detached.async_drain = None;
        let plan = detached.continuation(key).unwrap();
        assert!(!plan.unit_await.as_ref().unwrap().matches(
            &detached,
            &detached.functions[key],
            plan
        ));
        for corrupt in [
            (|p: &mut ContinuationPlan| p.sites[0].task_slot = 1) as fn(&mut ContinuationPlan),
            |p| p.sites[0].edge = ResumeEdge::Jump(ResumePc::FIRST),
            |p| p.sites[0].incoming_mask = 1,
            |p| p.sites[0].outgoing_mask = 1,
            |p| p.sites[0].new_spill_mask = 1,
            |p| p.sites[0].writeback_mask = 1,
            |p| p.slots[0] = ResumeSlot::Scalar,
            |p| p.unit_await.as_mut().unwrap().operand = p.sites[0].await_id,
        ] {
            let mut changed = (*p).clone();
            corrupt(changed.resumable_tasks.get_mut(key).unwrap());
            assert!(!d.matches(&changed));
        }
    }
}
