use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use super::{
    assert_completed, call, index, loaded, Event, Ledger, Origin, OwnedWorkerShutdown, Route,
    TaskOutcome,
};
use crate::scheduler::ordinary_ownership::{BlockingChannelWait, ChannelWaitProbe, DrainStatus};
use crate::scheduler::{OwnedScheduler, SchedulerBinding};
use crate::value::{Obj, Shared};
use crate::{Diagnostic, Span, Value};

const WAIT: Duration = Duration::from_secs(3);
const SOURCE: &str = r#"
fn data() -> Channel<int64> {
    let ch: Channel<int64> = Channel.Create(1);
    return ch;
}
fn marker() -> Channel<int64> {
    let ch: Channel<int64> = Channel.Create(2);
    return ch;
}
fn send(data: Channel<int64>, marker: Channel<int64>, capture: Arc<int64>) {
    data.Send(capture.Get());
    Assert(marker.TrySend(capture.Get()));
}
fn receive(data: Channel<int64>, marker: Channel<int64>, capture: Arc<int64>) {
    let value = data.Receive();
    Assert(marker.TrySend(value + capture.Get()));
}
fn peer_send(data: Channel<int64>, marker: Channel<int64>) {
    data.Send(40);
    Assert(marker.TrySend(40));
}
fn peer_receive(data: Channel<int64>, marker: Channel<int64>) {
    let value = data.Receive();
    Assert(marker.TrySend(value));
}
fn start_send(data: Channel<int64>, marker: Channel<int64>, capture: Arc<int64>) -> Task {
    return Task.Launch(send, data, marker, capture);
}
fn start_receive(data: Channel<int64>, marker: Channel<int64>, capture: Arc<int64>) -> Task {
    return Task.Launch(receive, data, marker, capture);
}
fn start_peer_send(data: Channel<int64>, marker: Channel<int64>) -> Task {
    return Task.Launch(peer_send, data, marker);
}
fn start_peer_receive(data: Channel<int64>, marker: Channel<int64>) -> Task {
    return Task.Launch(peer_receive, data, marker);
}
fn seed(data: Channel<int64>, value: int64) { Assert(data.TrySend(value)); }
fn read(data: Channel<int64>) -> int64 { return data.ReceiveOr(-1); }
fn size(data: Channel<int64>) -> int64 { return data.Len(); }
fn is_closed(data: Channel<int64>) -> bool { return data.IsClosed(); }
fn close_channel(data: Channel<int64>) { data.Close(); }
fn cancelled(task: Task) -> bool { return task.IsDone() && task.IsCancelled(); }
fn fail() { Assert(false); }
"#;

fn id(value: &Value, key: &str) -> i64 {
    let Value::Obj(object) = value else { panic!("expected genuine fixture handle") };
    let object = object.borrow();
    assert_eq!(object.key, key);
    object.fields.iter().find_map(|(name, value)| match (name.as_str(), value) {
        ("id", Value::Int(id)) => Some(*id),
        _ => None,
    }).unwrap()
}

fn number(value: Value) -> i64 {
    let Value::Int(number) = value else { panic!("expected int from fixture") };
    number
}

fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let stop = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < stop, "{what}");
        std::thread::yield_now();
    }
}

fn check_original(actual: &[Diagnostic], original: &Diagnostic) {
    let [actual] = actual else { panic!("root did not preserve the one first error: {actual:?}") };
    assert_eq!(actual.message, "runtime error: assertion failed");
    assert_eq!(actual.message, original.message);
    assert_eq!(actual.span, original.span);
    assert_eq!(actual.code, original.code);
    assert_eq!(actual.notes, original.notes);
}

fn handoff(operation: BlockingChannelWait, close_before_ready: bool) {
    let mut vm = loaded(SOURCE);
    vm.scheduler = Some(SchedulerBinding::Owned(OwnedScheduler::new(2, vm.fs_grants.clone())));
    let mut peer = loaded(SOURCE);
    peer.attach_scheduler(vm.scheduler.as_ref().unwrap().queue().clone());
    let mut control = loaded(SOURCE);

    let data = call(&mut control, "data", vec![]);
    let markers = call(&mut control, "marker", vec![]);
    let peer_markers = call(&mut control, "marker", vec![]);
    let capture = Arc::new(Mutex::new(Shared::Int(7)));
    let start_sending = operation == BlockingChannelWait::Send;
    if start_sending {
        // Capacity one, actually full. The waiting sender will later have a
        // spare physical slot because popping never shrinks the backing.
        call(&mut control, "seed", vec![data.clone(), Value::Int(11)]);
    }

    let (owned, scope, entry) = Ledger::test_scope();
    vm.ordinary_owner = Some(entry);
    let (peer_ledger, peer_entry) = Ledger::test_entry();
    peer.ordinary_owner = Some(peer_entry);
    let probe: ChannelWaitProbe = owned.observe_channel_wait(id(&data, Obj::CHANNEL_KEY), operation);
    let (report, result) = mpsc::channel();
    let mut closer = None;

    let observed = catch_unwind(AssertUnwindSafe(|| {
        let worker = call(&mut vm, if start_sending { "start_send" } else { "start_receive" },
            vec![data.clone(), markers.clone(), Value::Arc(capture.clone())]);
        let worker_id = id(&worker, Obj::TASK_KEY);
        assert_eq!(probe.entered.recv_timeout(WAIT).unwrap(), worker_id);
        // Real ordinary worker entered the target wait and is paused after
        // its last old check. The other ledger has no access to its fence.
        assert!(owned.snapshot().2.contains(&Event::Running(worker_id)));
        assert!(Arc::strong_count(&capture) > 1);
        let original = vm.call_function(0, "fail", vec![], Span::default()).unwrap_err()
            .diagnostic(vm.project().unwrap());
        assert_eq!(original.message, "runtime error: assertion failed");
        let mut scope = Some(scope);
        if close_before_ready {
            let close = scope.take().unwrap();
            let error = original.clone();
            closer = Some(std::thread::spawn(move || {
                let result = close.on_error(error, WAIT);
                let _ = report.send(result);
            }));
            until("owner's close was not published", || owned.close_published());
        }

        // Supply the exact readiness that used to bypass or race with the
        // checked close condition. This is an actual worker in another domain.
        let other = call(&mut peer,
            if start_sending { "start_peer_receive" } else { "start_peer_send" },
            vec![data.clone(), peer_markers.clone()]);
        let other_id = id(&other, Obj::TASK_KEY);
        assert_ne!(worker_id, other_id);
        until("independent peer did not retire", || {
            peer_ledger.snapshot().2.contains(&Event::Retired(other_id))
        });
        let (reserved, live, peer_events) = peer_ledger.snapshot();
        assert_eq!((reserved, live), (0, 0));
        assert_completed(&peer_events, other_id, Origin::Entry, None);
        assert_eq!(number(call(&mut control, "read", vec![peer_markers.clone()])),
            if start_sending { 11 } else { 40 });
        assert_eq!(number(call(&mut control, "read", vec![peer_markers.clone()])), -1);
        assert_eq!(number(call(&mut control, "size", vec![data.clone()])),
            if start_sending { 0 } else { 1 });
        assert_eq!(number(call(&mut control, "size", vec![markers.clone()])), 0);

        probe.release.send(()).unwrap();
        probe.resumed.recv_timeout(WAIT).unwrap();
        let drained = if close_before_ready {
            result.recv_timeout(WAIT).unwrap()
        } else {
            until("healthy worker did not retire", || {
                owned.snapshot().2.contains(&Event::Retired(worker_id))
            });
            assert!(!owned.close_published(), "healthy transfer must precede close");
            scope.take().unwrap().on_error(original.clone(), WAIT)
        };
        assert_eq!(drained.status, DrainStatus::Quiet);
        check_original(&drained.diagnostics, &original);

        let (reserved, live, events) = owned.snapshot();
        assert_eq!((reserved, live), (0, 0));
        assert_eq!(events.iter().filter(|event| matches!(event, Event::Bound(..))).count(), 1);
        assert!(!events.iter().any(|event| matches!(*event, Event::Bound(id, ..) if id == other_id)));
        if close_before_ready {
            let terminal = index(&events, Event::Terminal(worker_id, TaskOutcome::Cancelled));
            let body = index(&events, Event::BodyRetired(worker_id));
            assert!(terminal.max(body) < index(&events, Event::Retired(worker_id)));
            assert!(matches!(call(&mut control, "cancelled", vec![worker]), Value::Bool(true)));
        } else {
            assert_completed(&events, worker_id, Origin::Entry, None);
            assert!(matches!(call(&mut control, "cancelled", vec![worker]), Value::Bool(false)));
        }
        assert_eq!(Arc::strong_count(&capture), 1, "worker released its real capture");
        assert!(matches!(call(&mut control, "is_closed", vec![data.clone()]), Value::Bool(false)));
        let (expected_data, expected_marker) = match (start_sending, close_before_ready) {
            (true, true) => (-1, -1),
            (false, true) => (40, -1), // the blocked receiver did not dequeue the peer's value
            (true, false) => (7, 7),
            (false, false) => (-1, 47),
        };
        assert_eq!(number(call(&mut control, "read", vec![data.clone()])), expected_data);
        assert_eq!(number(call(&mut control, "read", vec![data.clone()])), -1);
        assert_eq!(number(call(&mut control, "read", vec![markers.clone()])), expected_marker);
        assert_eq!(number(call(&mut control, "read", vec![markers.clone()])), -1);
        call(&mut control, "seed", vec![data.clone(), Value::Int(99)]);
        assert_eq!(number(call(&mut control, "read", vec![data.clone()])), 99);
    }));

    // Bounded test-only fence cleanup also runs on failed observations.
    // Only these fixture endpoints are closed, after recording the oracle.
    drop(probe);
    call(&mut control, "close_channel", vec![data]);
    if let Some(thread) = closer {
        until("fixture close controller did not finish", || thread.is_finished());
        thread.join().unwrap();
    }
    until("fixture endpoints did not retire after release", || {
        let (owned_reserved, owned_live, _) = owned.snapshot();
        let (peer_reserved, peer_live, _) = peer_ledger.snapshot();
        (owned_reserved, owned_live, peer_reserved, peer_live) == (0, 0, 0, 0)
    });
    assert_eq!(vm.finish_owned_workers(), Some(OwnedWorkerShutdown { joined: 2, panicked: 0 }));
    observed.unwrap_or_else(|failure| resume_unwind(failure));
}

#[test]
fn owned_blocked_send_cannot_append_when_its_root_close_wins() {
    handoff(BlockingChannelWait::Send, true);
}

#[test]
fn owned_blocked_receive_cannot_consume_when_its_root_close_wins() {
    handoff(BlockingChannelWait::Receive, true);
}

#[test]
fn owned_channel_transfers_commit_once_and_survive_a_later_close() {
    handoff(BlockingChannelWait::Send, false);
    handoff(BlockingChannelWait::Receive, false);
}
