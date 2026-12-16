use super::{ordinary_ownership::{Event, Ledger, Origin, Route}, OwnedScheduler, SendValue};
use crate::builtins::{self, rejected_task_probe::{self, Probe, Snapshot}, FsGrants, TaskOutcome};
use crate::profiler::Profiler;
use crate::value::Shared;
use std::sync::{Arc, Mutex, OnceLock, atomic::Ordering};

#[test]
fn rejected_ordinary_job_retires_ownership_before_failed_publication() {
    // Close a real pool through the owned shutdown path. The later offer
    // traverses normal submission and rejects; no worker may receive it.
    let owned = OwnedScheduler::new(1, Arc::new(FsGrants::default()));
    let queue = owned.0.clone();
    assert_eq!(owned.finish(), Some((1, 0)));
    let (ledger, entry) = Ledger::test_entry();

    let source = "fn work(argument: Arc<int64>) {} fn main() {}";
    let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
        .expect("real checked worker");
    let profile = Profiler::new().shared();
    let argument = Arc::new(Mutex::new(Shared::Int(91)));
    let (id, cancellation, body) = builtins::create_owned_task_state(
        None, None, queue.identity(), Some(entry.reserve().expect("root offer")), Route::Ordinary,
    );
    let at_publication = Arc::new(OnceLock::new());
    let cancel_pin = Arc::downgrade(&cancellation);
    rejected_task_probe::arm(id, Probe {
        project: Arc::downgrade(&project),
        profile: Arc::downgrade(&profile),
        argument: Arc::downgrade(&argument),
        cancellation: cancel_pin.clone(),
        scheduler: Arc::downgrade(&queue),
        at_publication: at_publication.clone(),
    });
    queue.submit_task(project, 0, "work".into(), vec![SendValue::Arc(argument)],
        id, cancellation, false, body, Some(profile));

    // At the actual terminal write, no payload remains. The publisher's
    // active cancellation pin and the scheduler's pending ticket still exist.
    assert_eq!(at_publication.get(), Some(&Snapshot {
        outcome: TaskOutcome::Failed,
        project: 0,
        profile: 0,
        argument: 0,
        cancellation: 1,
        scheduler: 2, // local queue plus its still-live pending ticket
    }));
    assert_eq!(cancel_pin.strong_count(), 0);
    assert_eq!(Arc::strong_count(&queue), 1);
    assert_eq!(queue.state.pending.load(Ordering::SeqCst), 0);
    assert_eq!(builtins::probe_resume(id), (0, false, true));
    assert_eq!(builtins::probe_scope(id), (0, true, true));
    assert_eq!(ledger.snapshot(), (0, 0, vec![
        Event::Bound(id, Origin::Entry, None, Route::Ordinary),
        Event::Rejected(id),
        Event::Terminal(id, TaskOutcome::Failed),
        Event::BodyRetired(id),
        Event::Retired(id),
    ]));
}

#[test]
fn ordinary_startup_failure_and_precancellation_retire_exact_offered_captures() {
    use crate::{host::BufferHost, Vm};
    use std::sync::atomic::AtomicBool;

    // A checked cold initializer fails at runtime, before the worker body.
    // No actual files, child processes, timers or threaded waits in Wang.
    let source = r#"
        fn initialize(divisor: int64) -> int64 { return 7 / divisor; }
        let startup = initialize(0);
        fn work(argument: Arc<int64>) { Assert(false); }
        fn main() {}
    "#;
    let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
        .expect("ordinary VM startup fixture checks");
    assert!(Vm::new(BufferHost::new()).load(project.clone(), false).is_err(),
        "fixture must fail in cold initialization, not inside work");

    let (ledger, entry) = Ledger::test_entry();
    let owned = OwnedScheduler::new(1, Arc::new(FsGrants::default()));
    let queue = owned.0.clone();
    let mut probes = Vec::new();
    for (cancelled, outcome) in [(false, TaskOutcome::Failed), (true, TaskOutcome::Cancelled)] {
        let argument = Arc::new(Mutex::new(Shared::Int(91)));
        let profile = Profiler::new().shared();
        let token = Arc::new(AtomicBool::new(cancelled));
        let (id, cancel, body) = builtins::create_owned_task_state(
            Some(token), None, queue.identity(), Some(entry.reserve().unwrap()), Route::Ordinary,
        );
        let at_publication = Arc::new(OnceLock::new());
        let cancel_pin = Arc::downgrade(&cancel);
        let argument_pin = Arc::downgrade(&argument);
        rejected_task_probe::arm(id, Probe {
            project: Arc::downgrade(&project),
            profile: Arc::downgrade(&profile),
            argument: argument_pin.clone(),
            cancellation: cancel_pin.clone(),
            scheduler: Arc::downgrade(&queue),
            at_publication: at_publication.clone(),
        });
        queue.submit_task(project.clone(), 0, "work".into(), vec![SendValue::Arc(argument)],
            id, cancel, false, body, Some(profile));
        probes.push((id, outcome, at_publication, argument_pin, cancel_pin));
    }

    assert_eq!(owned.finish(), Some((1, 0)));
    assert_eq!(queue.state.pending.load(Ordering::SeqCst), 0);
    let (reserved, live, events) = ledger.snapshot();
    assert_eq!((reserved, live), (0, 0));
    for (id, outcome, at_publication, argument, cancel) in probes {
        let snapshot = at_publication.get().expect("terminal published exactly once");
        assert_eq!(snapshot.outcome, outcome);
        assert_eq!(snapshot.argument, 0);
        assert_eq!(snapshot.profile, 0);
        assert_eq!(snapshot.cancellation, 1, "only terminal publication still pins cancellation");
        assert!(argument.upgrade().is_none() && cancel.upgrade().is_none());
        assert_eq!(events.iter().filter(|e| **e == Event::Terminal(id, outcome)).count(), 1);
        let terminal = events.iter().position(|e| *e == Event::Terminal(id, outcome)).unwrap();
        let retired = events.iter().position(|e| *e == Event::Retired(id)).unwrap();
        assert!(terminal < retired);
    }
}
