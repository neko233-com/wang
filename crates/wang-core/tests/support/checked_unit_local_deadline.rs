//! E2 is a checked local producer, not an untyped Task capture. No worker runs here.
use super::{check, reject_select};
use std::collections::BTreeSet;
use wang_core::{
    ast::{BinOp, ExprId, ExprKind},
    checker::Res,
    ir::{
        executable_body, AsyncOutput, Inputs, Integer, ResumeEdge, ResumePc, ResumeSlot, Statement,
        RESUME_PRODUCED_DEADLINE, TYPED_ASYNC_ENABLED,
    },
    types::IntTy,
};
const SOURCE: &str = include_str!("typed_unit_local_deadline.wang.txt");

#[test]
fn unit_local_deadline_binds_the_producer_and_three_distinct_joined_receipts() {
    let result = check(SOURCE);
    if !TYPED_ASYNC_ENABLED {
        assert!(
            result.is_err(),
            "no synchronous fallback for typed deadlines"
        );
        return;
    }
    let p = result.unwrap();
    let key = format!("m{}::activate", p.entry);
    let f = &p.functions[&key];
    let d = p.async_local_deadline_for(&key).unwrap();
    assert_eq!(d.worker_key(), key);
    assert!(d.matches(&p) && p.may_unwind_fallible_task(&key));
    assert!(p.async_timer_observer_for(&key).is_none());
    assert!(p.async_local_deadline_for(&p.main_key().unwrap()).is_none());
    let plan = p.continuation(&key).unwrap();
    assert_eq!(
        plan.slots,
        [
            ResumeSlot::Scalar,
            ResumeSlot::Channel,
            ResumeSlot::RetainedArc
        ]
    );
    assert_eq!(
        (plan.packed_targets(), plan.packed_edges()),
        (RESUME_PRODUCED_DEADLINE, 0)
    );
    assert!(plan.child_start.is_none() && plan.counted_loop.is_none() && plan.spills.is_empty());
    let [site] = &plan.sites[..] else { panic!() };
    assert_eq!(
        (site.pc, site.await_id, site.edge),
        (ResumePc::FIRST, d.await_id(), ResumeEdge::Stop)
    );
    let unit = plan.unit_site(site.pc).unwrap();
    assert!(unit.matches(&p, f, plan));
    assert_eq!(
        (unit.binding.as_str(), unit.operand),
        ("deadline", d.operand())
    );
    let body = executable_body(&p, f).unwrap().unwrap();
    let start = plan.deadline_start.as_ref().unwrap();
    assert_eq!(start.producer, d.producer());
    assert_eq!(start.prefix(body).unwrap().len(), 1);
    let delay = start.delay(body).unwrap();
    let Res::Compute { op } = &p.resolutions[delay.id as usize] else {
        panic!()
    };
    assert_eq!(op.integer, Some(Integer::Signed(IntTy::I32)));
    assert!(
        matches!(op.bind(delay),Ok(Inputs::Binary(BinOp::Add,left,right))
        if matches!(&left.kind,ExprKind::Ident(n) if n=="delay") && matches!(right.kind,ExprKind::Int(0)))
    );
    let [wait, _, _] = site.instructions(body).unwrap() else {
        panic!()
    };
    let Statement::Bind { init, .. } = &wait.op else {
        panic!()
    };
    let Res::Compute { op } = &p.resolutions[init.id as usize] else {
        panic!()
    };
    assert!(matches!(op.bind(init),Ok(Inputs::AwaitUnit(e)) if e.id==d.operand()));
    let ids = 0..p.resolutions.len() as ExprId;
    assert_eq!(
        ids.clone()
            .filter(|&id| p.async_start(id).is_some())
            .collect::<Vec<_>>(),
        d.starts()
    );
    assert_eq!(d.signals().len(), 2);
    assert_eq!(
        (
            d.starts().len(),
            d.root_receives().len(),
            d.root_joins().len()
        ),
        (3, 3, 3)
    );
    let mut events = BTreeSet::from([d.producer(), d.await_id(), d.operand()]);
    for &id in d
        .signals()
        .iter()
        .chain(d.starts())
        .chain(d.root_receives())
    {
        assert!(events.insert(id));
    }
    assert_eq!(events.len(), 11);
    assert_eq!(
        events,
        ids.filter(|&id| p.async_local_deadline_site(id).is_some())
            .collect::<BTreeSet<_>>()
    );
    for i in 0..3 {
        let id = d.starts()[i];
        assert!(d.is_direct_start(id));
        let launch = p.async_start(id).unwrap();
        assert_eq!(launch.target, key);
        assert_eq!(launch.result, AsyncOutput::Unit);
        assert!(events.insert(d.root_joins()[i]));
        assert!(!d.is_direct_start(d.root_joins()[i]));
        for (event, name) in [
            (d.root_joins()[i], "Join"),
            (d.root_receives()[i], "Receive"),
        ] {
            assert!(
                matches!(&p.resolutions[event as usize],Res::Method{name:actual} if actual==name)
            );
        }
    }
    assert!(events.insert(d.channel()));
    assert!(
        matches!(&p.resolutions[d.channel() as usize],Res::Builtin{name} if name=="Channel.Create")
    );
}

#[test]
fn unit_local_deadline_reproves_shifted_and_renamed_roles_from_source() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p = check(SOURCE).unwrap();
    let old = p
        .async_local_deadline_for(&format!("m{}::activate", p.entry))
        .unwrap();
    let renamed = SOURCE
        .replace("activate", "ignite")
        .replace("signals", "effects")
        .replace("payload", "owner")
        .replace("ready", "arrived")
        .replace("deadline", "clock")
        .replace("delay", "ms");
    let changed = check(&format!("fn extra()->int{{return 17;}}\n{renamed}")).unwrap();
    let next = changed
        .async_local_deadline_for(&format!("m{}::ignite", changed.entry))
        .unwrap();
    assert!(next.matches(&changed) && !old.matches(&changed));
    assert_ne!(old.producer(), next.producer());
    let shifted = check(&format!("fn extra()->int{{return 17;}}\n{SOURCE}")).unwrap();
    assert!(!old.matches(&shifted));
}

#[test]
fn unit_local_deadline_rejects_wrong_arms_effects_and_nonexclusive_signal_windows() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let src = SOURCE.replace("\r\n", "\n");
    for (old, new) in [
        ("delay + 0", "delay + 1"),
        ("delay + 0", "0 + delay"),
        ("Ready() => true", "Ready() => false"),
        ("Failed() => false", "Failed() => true"),
        ("Cancelled() => false", "Cancelled() => true"),
        ("if ready {", "if !ready {"),
        ("signals.TrySend(-1);", "signals.TrySend(-2);"),
        ("signals.TrySend(payload.Get());", "signals.TrySend(233);"),
        (
            "signals.TrySend(-1);",
            "signals.TrySend(-1); signals.TrySend(-1);",
        ),
        ("Channel.Create(1)", "Channel.Create(2)"),
        ("let base =", "signals.TrySend(9); let base ="),
        ("let base =", "let alias = signals; let base ="),
        ("let positive:", "signals.Close(); let positive:"),
        ("activate(positive,", "activate(immediate,"),
        (
            "timed.Join() && timed.IsCompleted()",
            "timed.IsCompleted() && timed.Join()",
        ),
        ("timed.Join()", "first.Join()"),
        ("!rejected.Join()", "!timed.Join()"),
        ("rejected.IsFailed()", "rejected.IsCompleted()"),
        ("!rejected.Cancel()", "!timed.Cancel()"),
        (
            "AssertEq(signals.Receive(), -1);",
            "AssertEq(signals.Receive(), 233);",
        ),
        ("AssertEq(signals.Receive(), 233);", ""),
        (
            "Assert(timed.Join() && timed.IsCompleted());\n    AssertEq(signals.Receive(), 233);",
            "AssertEq(signals.Receive(), 233);\n    Assert(timed.Join() && timed.IsCompleted());",
        ),
        ("fn main()", "fn hidden() { main(); }\nfn main()"),
    ] {
        reject_select(&src, old, new);
    }
    // Some malformed programs fail earlier in ordinary typing or the
    // deferred producer check, rather than at the root certificate.
    for (old, new) in [
        ("let deadline =", "var deadline ="),
        ("delay + 0", "60001"),
        (
            "let outcome_ready =",
            "let alias = deadline; let outcome_ready =",
        ),
        ("await deadline;", "await deadline.Join();"),
        (
            "let first = activate(",
            "let first = Task.LaunchResumable(activate, ",
        ),
    ] {
        let changed = src.replacen(old, new, 1);
        assert_ne!(changed, src);
        assert!(check(&changed).is_err(), "{new}");
    }
}
