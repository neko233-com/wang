use crate::builtins::{probe_resume, probe_scope, TaskOutcome};
use crate::host::StdHost;
use crate::interp::{OwnedWorkerShutdown, Vm};
use crate::scheduler::ordinary_ownership::{DrainStatus, Event, Ledger};
use crate::scheduler::{OwnedScheduler, SchedulerBinding};
use crate::{Span, Value};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(4);
const SOURCE: &str = r#"
fn make() -> Channel<bool> {
    let c: Channel<bool> = Channel.Create(2);
    return c;
}
fn hold(c: Channel<bool>) { c.Receive(); }
fn held(c: Channel<bool>) -> Task { return Task.Launch(hold, c); }
fn join_and_report(task: Task, output: Channel<bool>) {
    let joined = task.Join();
    output.Send(joined);
}
fn begin(task: Task, output: Channel<bool>) -> Task {
    return Task.Launch(join_and_report, task, output);
}
fn pulse(c: Channel<bool>) { c.Send(true); }
fn launch_pulse(c: Channel<bool>) -> Task { return Task.Launch(pulse, c); }
fn release(c: Channel<bool>) { c.TrySend(true); }
fn close_output(c: Channel<bool>) { c.Close(); }
fn observe(c: Channel<bool>) -> bool { return c.ReceiveOr(false); }
fn length(c: Channel<bool>) -> int64 { return c.Len(); }
fn cancel(task: Task) -> bool { return task.Cancel(); }
fn fail() { Assert(false); }
fn main() {}
"#;

fn call(vm: &mut Vm<StdHost>, name: &str, values: Vec<Value>) -> Value {
    vm.call_function(0, name, values, Span::default()).unwrap()
}

fn id(v: &Value) -> i64 {
    let Value::Obj(obj) = v else { panic!("expected task") };
    let obj = obj.borrow();
    obj.fields.iter().find_map(|(key, value)| match (key.as_str(), value) {
        ("id", Value::Int(id)) => Some(*id),
        _ => None,
    }).unwrap()
}

fn until(mut predicate: impl FnMut() -> bool) {
    let end = Instant::now() + WAIT;
    while !predicate() {
        assert!(Instant::now() < end, "ordinary Join fixture timed out");
        std::thread::yield_now();
    }
}

#[derive(Clone, Copy)]
enum Delivery { Success, CancelTarget, CloseOwner, CloseOutput }

fn exercise(delivery: Delivery) {
    exercise_source(delivery, SOURCE.to_owned());
}

fn exercise_source(delivery: Delivery, source: String) {
    let project = crate::driver::build_sources(
        "main.wang", &[("main.wang".into(), source)],
    ).unwrap();
    let mut vm = Vm::new(StdHost::with_args(Vec::new()));
    vm.load(project.clone(), false).unwrap();
    vm.scheduler = Some(SchedulerBinding::Owned(OwnedScheduler::new(2, vm.fs_grants.clone())));
    let mut peer = Vm::new(StdHost::with_args(Vec::new()));
    peer.load(project, false).unwrap();
    peer.attach_scheduler(vm.scheduler.as_ref().unwrap().queue().clone());
    let (peers, peer_entry) = Ledger::test_entry();
    peer.ordinary_owner = Some(peer_entry);
    let (owned, scope, entry) = Ledger::test_join_scope();
    vm.ordinary_owner = Some(entry);
    let gate = call(&mut peer, "make", vec![]);
    let output = call(&mut peer, "make", vec![]);
    let pulse = call(&mut peer, "make", vec![]);
    let target = call(&mut peer, "held", vec![gate.clone()]);
    let target_id = id(&target);
    let observed = catch_unwind(AssertUnwindSafe(|| {
        until(|| peers.snapshot().2.contains(&Event::Running(target_id)));
        let join = call(&mut vm, "begin", vec![target.clone(), output.clone()]);
        let join_id = id(&join);
        assert_ne!(join_id, target_id);
        until(|| probe_resume(target_id).0 == 1);
        assert_eq!(probe_scope(join_id), (0, false, false));
        assert!(owned.snapshot().2.contains(&Event::JoinParked(join_id)));

        // Target holds one of two real workers. This third, unrelated job
        // cannot complete unless the ordinary joiner freed the second worker.
        let other = call(&mut peer, "launch_pulse", vec![pulse.clone()]);
        until(|| peers.snapshot().2.contains(&Event::Retired(id(&other))));
        assert!(matches!(call(&mut peer, "observe", vec![pulse]), Value::Bool(true)));
        assert_eq!(probe_resume(target_id).0, 1);
        match delivery {
            Delivery::CloseOwner => {
                let original = vm.call_function(0, "fail", vec![], Span::default()).unwrap_err()
                    .diagnostic(vm.project().unwrap());
                let result = scope.on_error(original.clone(), WAIT);
                assert_eq!(result.status, DrainStatus::Quiet);
                assert_eq!(result.diagnostics.len(), 1);
                assert_eq!(result.diagnostics[0].message, original.message);
                assert_eq!(probe_scope(target_id), (0, false, false));
                assert_eq!(probe_resume(target_id).0, 0);
            }
            Delivery::Success => { call(&mut peer, "release", vec![gate.clone()]); }
            Delivery::CloseOutput => {
                // The peer closes only the actual output before releasing the
                // pending target. The checked suffix still performs Send.
                call(&mut peer, "close_output", vec![output.clone()]);
                call(&mut peer, "release", vec![gate.clone()]);
            }
            Delivery::CancelTarget => {
                assert!(matches!(call(&mut peer, "cancel", vec![target.clone()]), Value::Bool(true)));
            }
        }
        until(|| owned.snapshot().2.contains(&Event::Retired(join_id)));
        let (reserved, live, events) = owned.snapshot();
        assert_eq!((reserved, live), (0, 0));
        assert_eq!(probe_scope(join_id), (0, true, true));
        let cancelled = matches!(delivery, Delivery::CloseOwner);
        let failed = matches!(delivery, Delivery::CloseOutput);
        let expected = if cancelled { TaskOutcome::Cancelled } else if failed { TaskOutcome::Failed }
            else { TaskOutcome::Completed };
        assert_eq!(probe_resume(join_id), (0, cancelled, failed));
        for event in [Event::Running(join_id), Event::JoinParked(join_id),
            Event::BodyRetired(join_id), Event::Terminal(join_id, expected), Event::Retired(join_id)]
        {
            assert_eq!(events.iter().filter(|e| **e == event).count(), 1, "{events:?}");
        }
        for event in [Event::JoinReady(join_id), Event::JoinSuffix(join_id)] {
            assert_eq!(events.iter().filter(|e| **e == event).count(), usize::from(!cancelled));
        }
        let wrote = !cancelled && !failed;
        let count = call(&mut peer, "length", vec![output.clone()]);
        assert!(matches!(count, Value::Int(n) if n == i64::from(wrote)));
        if wrote {
            assert!(matches!(call(&mut peer, "observe", vec![output.clone()]),
                Value::Bool(v) if v == matches!(delivery, Delivery::Success)));
        }
    }));
    // This is a fixture-owned endpoint. Always release the real peer, including
    // when the optimized route was not taken or an assertion failed.
    call(&mut peer, "release", vec![gate]);
    until(|| peers.snapshot().1 == 0 && owned.snapshot().1 == 0);
    assert_eq!(vm.finish_owned_workers(), Some(OwnedWorkerShutdown { joined: 2, panicked: 0 }));
    observed.unwrap_or_else(|failure| resume_unwind(failure));
}

#[test]
fn ordinary_join_releases_worker_and_delivers_once() { exercise(Delivery::Success); }

#[test]
fn ordinary_join_closed_output_suffix_publishes_failed_after_cleanup() {
    exercise(Delivery::CloseOutput);
}

#[test]
fn ordinary_join_static_form_releases_worker_and_delivers_once() {
    exercise_source(Delivery::Success, SOURCE.replace("task.Join()", "Task.Join(task)"));
}

#[test]
fn ordinary_await_method_parks_and_delivers_target_cancellation_once() {
    exercise_source(Delivery::CancelTarget, SOURCE.replace("task.Join()", "task.Await()"));
}
#[test]
fn ordinary_join_cancelled_peer_delivers_false() { exercise(Delivery::CancelTarget); }
#[test]
fn ordinary_join_root_close_unlinks_without_cancelling_peer() { exercise(Delivery::CloseOwner); }

#[test]
fn ordinary_join_close_after_ready_cancels_before_suffix_and_waits_for_handoff() {
    let project = crate::driver::build_sources(
        "main.wang", &[("main.wang".into(), SOURCE.into())],
    ).unwrap();
    let mut vm = Vm::new(StdHost::with_args(Vec::new()));
    vm.load(project.clone(), false).unwrap();
    vm.scheduler = Some(SchedulerBinding::Owned(OwnedScheduler::new(2, vm.fs_grants.clone())));
    let mut peer = Vm::new(StdHost::with_args(Vec::new()));
    peer.load(project, false).unwrap();
    peer.attach_scheduler(vm.scheduler.as_ref().unwrap().queue().clone());

    let (peers, peer_entry) = Ledger::test_entry();
    peer.ordinary_owner = Some(peer_entry);
    let (owned, scope, entry) = Ledger::test_join_scope();
    vm.ordinary_owner = Some(entry);
    let first_gate = call(&mut peer, "make", vec![]);
    let other_gate = call(&mut peer, "make", vec![]);
    let output = call(&mut peer, "make", vec![]);
    let target = call(&mut peer, "held", vec![first_gate.clone()]);
    let target_id = id(&target);
    let mut scope = Some(scope);
    let mut controller = None;
    let mut expected = None;
    let fence = owned.probe_next_handoff();

    let observed = catch_unwind(AssertUnwindSafe(|| {
        until(|| peers.snapshot().2.contains(&Event::Running(target_id)));
        let observer = call(&mut vm, "begin", vec![target, output.clone()]);
        let observer_id = id(&observer);
        until(|| probe_resume(target_id).0 == 1);
        assert!(owned.snapshot().2.contains(&Event::JoinParked(observer_id)));

        let other_id = id(&call(&mut peer, "held", vec![other_gate.clone()]));
        assert_ne!(other_id, observer_id);
        assert_ne!(other_id, target_id);
        until(|| peers.snapshot().2.contains(&Event::Running(other_id)));

        // Both workers are occupied: this target's real publication will
        // queue the observer, then stop on its winning handoff tail; the
        // independent worker still cannot pass its original channel wait.
        call(&mut peer, "release", vec![first_gate.clone()]);
        assert_eq!(fence.waiting.recv_timeout(WAIT).unwrap(), observer_id);
        assert_eq!(probe_resume(target_id).0, 0);
        assert_eq!(probe_scope(target_id), (0, true, true));
        assert_eq!(probe_scope(observer_id), (0, false, false));
        let (_, live, events) = owned.snapshot();
        assert_eq!(live, 1);
        assert!(events.contains(&Event::JoinReady(observer_id)));
        assert!(!events.contains(&Event::JoinSuffix(observer_id)));

        let first = vm.call_function(0, "fail", vec![], Span::default()).unwrap_err()
            .diagnostic(vm.project().unwrap());
        expected = Some(first.clone());
        let close = scope.take().unwrap();
        controller = Some(std::thread::spawn(move || close.on_error(first, Duration::from_secs(8))));
        until(|| owned.close_published());
        // Now let the independent worker return. The ready observer's
        // one delivery is dequeued after close, but its checked Send must
        // never publish; the winning handoff receipt still keeps it live.
        assert!(!owned.snapshot().2.contains(&Event::JoinSuffix(observer_id)));
        call(&mut peer, "release", vec![other_gate.clone()]);
        until(|| {
            let (_, _, events) = owned.snapshot();
            events.contains(&Event::BodyRetired(observer_id))
                && events.contains(&Event::Terminal(observer_id, TaskOutcome::Cancelled))
        });
        assert!(matches!(call(&mut peer, "length", vec![output.clone()]), Value::Int(0)));
        let (reserved, live, events) = owned.snapshot();
        assert_eq!((reserved, live), (0, 1));
        assert!(!events.contains(&Event::Retired(observer_id)));
        assert!(!controller.as_ref().unwrap().is_finished());

        (observer_id, other_id)
    }));

    // Always unblock the real fixture endpoints and tail, even if the
    // observer regresses to old synchronous Join or an assertion fails.
    call(&mut peer, "release", vec![first_gate]);
    call(&mut peer, "release", vec![other_gate]);
    let _ = fence.release.send(());
    let drained = controller.map(|worker| {
        until(|| worker.is_finished());
        worker.join().unwrap()
    });
    until(|| peers.snapshot().1 == 0 && owned.snapshot().1 == 0);
    assert_eq!(vm.finish_owned_workers(), Some(OwnedWorkerShutdown { joined: 2, panicked: 0 }));
    let (observer_id, other_id) = observed.unwrap_or_else(|failure| resume_unwind(failure));

    let drained = drained.expect("real close controller");
    assert_eq!(drained.status, DrainStatus::Quiet);
    let [original] = drained.diagnostics.as_slice() else {
        panic!("expected only the original error: {:?}", drained.diagnostics);
    };
    let expected = expected.unwrap();
    assert_eq!(original.message, expected.message);
    assert_eq!(original.code, expected.code);
    assert_eq!(original.span, expected.span);
    assert_eq!(original.notes, expected.notes);

    let (reserved, live, events) = owned.snapshot();
    assert_eq!((reserved, live), (0, 0));
    assert_eq!(events.iter().filter(|event| matches!(event, Event::Bound(..))).count(), 1);
    let once = |wanted: Event| {
        let mut matches = events.iter().enumerate().filter(|(_, event)| **event == wanted);
        let first = matches.next().unwrap_or_else(|| panic!("missing {wanted:?}: {events:?}")).0;
        assert!(matches.next().is_none(), "duplicate {wanted:?}: {events:?}");
        first
    };
    let ready = once(Event::JoinReady(observer_id));
    // JoinSuffix marks the dequeued turn, not an evaluated Wang suffix.
    let turn = once(Event::JoinSuffix(observer_id));
    let terminal = once(Event::Terminal(observer_id, TaskOutcome::Cancelled));
    let retired = once(Event::Retired(observer_id));
    assert!(once(Event::JoinParked(observer_id)) < ready && ready < turn && turn < terminal);
    assert!(terminal.max(once(Event::BodyRetired(observer_id))) < retired);
    assert_eq!(probe_scope(observer_id), (0, true, true));
    assert_eq!(probe_resume(target_id), (0, false, false));
    assert!(matches!(call(&mut peer, "length", vec![output]), Value::Int(0)));
    let peer_events = peers.snapshot().2;
    for id in [target_id, other_id] {
        assert_eq!(peer_events.iter().filter(|e| **e == Event::Terminal(id, TaskOutcome::Completed)).count(), 1);
        assert_eq!(peer_events.iter().filter(|e| **e == Event::Retired(id)).count(), 1);
    }
}
