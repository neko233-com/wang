//! A child-local producer, one private report and an independent timer.
//! This group checks the graph; it does not launch jobs or wait on files.
use super::{check, reject_select};
use std::collections::BTreeSet;
use wang_core::{
    ast::{ExprId, ExprKind},
    checker::Res,
    ir::{
        executable_body, AsyncOutput, Inputs, ResumeEdge, ResumePc, ResumeSlot, Statement,
        RESUME_PRODUCED_DEADLINE, TYPED_ASYNC_ENABLED,
    },
};

const SOURCE: &str = include_str!("typed_unit_local_deadline_workers.wang.txt");

#[test]
fn unit_local_deadline_scope_binds_one_owner_and_excludes_the_service() {
    let result = check(SOURCE);
    if !TYPED_ASYNC_ENABLED {
        assert!(
            result.is_err(),
            "no synchronous fallback for a scoped deadline"
        );
        return;
    }
    let p = result.unwrap();
    let child = format!("m{}::activate", p.entry);
    let parent = format!("m{}::scene", p.entry);
    let f = &p.functions[&child];
    let d = p.async_local_deadline_for(&child).unwrap();
    let s = d.scope().unwrap();
    assert_eq!(d.worker_key(), child);
    assert_eq!(s.parent_key(), parent);
    assert_eq!(p.async_local_deadline_for(&parent), Some(d));
    assert!(p.async_local_deadline_for(&p.main_key().unwrap()).is_none());
    assert!(d.matches(&p) && p.may_unwind_fallible_task(&child));
    assert!(!p.is_async_driver(&parent));
    assert!(p.async_scope_parent(&parent).is_none());
    assert!(p.async_scope_for_start(s.child_start()).is_none());
    assert!(d.starts().is_empty() && d.root_joins().is_empty() && d.root_receives().is_empty());
    assert!(!d.is_direct_start(s.child_start()) && !d.is_direct_start(s.launch()));
    let plan = p.continuation(&child).unwrap();
    assert_eq!(
        plan.slots,
        [
            ResumeSlot::Scalar,
            ResumeSlot::RetainedArc,
            ResumeSlot::Channel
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
    assert!(matches!(&start.delay(body).unwrap().kind,ExprKind::Ident(n) if n=="delay"));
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
    assert!(s.handoff(body).is_none());
    let callback = executable_body(&p, &p.functions[&parent]).unwrap().unwrap();
    let (send, receiver, call, operand) = s.handoff(callback).unwrap();
    assert_eq!(
        (send.id, receiver.id, call.id, operand.id),
        (s.send(), s.receiver(), s.child_start(), s.operand())
    );
    assert!(matches!(&operand.kind, ExprKind::Ident(n) if n=="activation"));
    assert!(
        matches!(&p.resolutions[s.worker_ref() as usize],Res::FnRef{module,name} if *module==p.entry && name=="scene")
    );
    let ids = 0..p.resolutions.len() as ExprId;
    assert_eq!(
        ids.clone()
            .filter(|&id| p.async_start(id).is_some())
            .collect::<Vec<_>>(),
        [call.id]
    );
    let launch = p.async_start(call.id).unwrap();
    assert_eq!(launch.target, child);
    assert_eq!(launch.result, AsyncOutput::Unit);
    let [signal] = d.signals() else { panic!() };
    let mut sites = BTreeSet::from([
        d.producer(),
        d.await_id(),
        d.operand(),
        *signal,
        s.launch(),
        call.id,
        send.id,
        s.receive(),
    ]);
    assert_eq!(sites.len(), 8);
    assert_eq!(
        sites,
        ids.clone()
            .filter(|&i| p.async_local_deadline_site(i).is_some())
            .collect::<BTreeSet<_>>()
    );
    assert_eq!(d.channel(), s.channel());
    for id in [
        s.worker_ref(),
        s.channel(),
        s.report(),
        s.operand(),
        s.receiver(),
        s.service(),
    ] {
        assert!(sites.insert(id));
    }
    assert_eq!(
        ids.filter(|&i| p.async_local_deadline_service(i).is_some())
            .collect::<Vec<_>>(),
        [s.service()]
    );
    assert_eq!(p.async_local_deadline_service(s.service()), Some(d));
    let direct = check(include_str!("typed_unit_local_deadline.wang.txt")).unwrap();
    assert!(direct
        .async_local_deadline_for(&child)
        .unwrap()
        .scope()
        .is_none());
    assert!((0..direct.resolutions.len() as ExprId)
        .all(|i| direct.async_local_deadline_service(i).is_none()));
}

#[test]
fn unit_local_deadline_scope_rebuilds_renamed_and_shifted_entries() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let original = check(SOURCE).unwrap();
    let source = SOURCE
        .replace("activate", "ignite")
        .replace("scene", "stage")
        .replace("effects", "signals")
        .replace("shared", "owner")
        .replace("delay", "ms")
        .replace("ready", "finished");
    let p = check(&format!("fn extra() -> int {{ return 17; }}\n{source}")).unwrap();
    let d = p
        .async_local_deadline_for(&format!("m{}::ignite", p.entry))
        .unwrap();
    assert!(d.matches(&p));
    assert_eq!(
        d.scope().unwrap().parent_key(),
        format!("m{}::stage", p.entry)
    );
    let prior = original
        .async_local_deadline_for(&format!("m{}::activate", original.entry))
        .unwrap();
    assert!(!prior.matches(&p));
    assert_ne!(prior.producer(), d.producer());
}

#[test]
fn unit_local_deadline_scope_rejects_unowned_receipts_reordered_cleanup_and_mixed_protocols() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let source = SOURCE.replace("\r\n", "\n");
    for (from, to) in [
        ("Task.AfterMs(delay)", "Task.AfterMs(delay + 0)"),
        ("if ready {", "if !ready {"),
        (
            "TaskOutcome.Cancelled() => false",
            "TaskOutcome.Cancelled() => true",
        ),
        (
            "effects.TrySend(shared.Get());",
            "effects.TrySend(shared.Get()); effects.TrySend(shared.Get());",
        ),
        (
            "effects.TrySend(shared.Get());\n    }",
            "effects.TrySend(shared.Get());\n    } else { effects.TrySend(shared.Get()); }",
        ),
        ("Task.LaunchScoped(", "Task.Launch("),
        ("report.Send(activation);", "report.TrySend(activation);"),
        (
            "report.Send(activation);",
            "report.Send(activation); report.Send(activation);",
        ),
        (
            "Channel<Task> = Channel.Create(1)",
            "Channel<Task> = Channel.Create(2)",
        ),
        (
            "Channel<int64> = Channel.Create(1)",
            "Channel<int64> = Channel.Create(2)",
        ),
        (
            "let activation = report.Receive();",
            "let pipe = report; let activation = pipe.Receive();",
        ),
        (
            "let scope = Task.",
            "report.Send(service); let scope = Task.",
        ),
        ("60000;", "59999;"),
        (
            "let service = Task.AfterMs(delay);",
            "let service = Task.AfterMs(60000);",
        ),
        ("Assert(!service.IsDone());", ""),
        ("cancel-produced-deadline", "start-produced-deadline"),
        ("Time.SleepMs(2);", "Time.SleepMs(3);"),
        ("!scope.IsDone()", "!service.IsDone()"),
        ("Assert(scope.Cancel());", "Assert(activation.Cancel());"),
        ("!activation.Join()", "!scope.Join()"),
        ("scope.IsCancelled()", "activation.IsCancelled()"),
        ("effects.Len(), 0", "effects.Len(), 1"),
        (
            "shared.StrongCount(), baseline",
            "shared.StrongCount(), shared.StrongCount()",
        ),
        ("service.Cancel()", "scope.Cancel()"),
        ("!service.Join()", "!activation.Join()"),
    ] {
        reject_select(&source, from, to)
    }
    let hidden=source.replace("fn main()", "fn hidden(delay:int32, shared:Arc<int64>, effects:Channel<int64>, report:Channel<Task>) { Task.Launch(scene, delay, shared, effects, report); }\nfn main()");
    assert!(check(&hidden).is_err());
}
