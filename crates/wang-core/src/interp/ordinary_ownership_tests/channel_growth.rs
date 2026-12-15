use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use super::{
    assert_completed, call, finish, index, install_single_worker, loaded, Event, Ledger, Origin,
    Route, TaskOutcome,
};
use crate::builtins::probe_channel_backing;
use crate::scheduler::ordinary_ownership::{BlockingChannelWait, DrainStatus};
use crate::value::{Obj, Shared};
use crate::{Diagnostic, Span, Value, Vm};

const WAIT: Duration = Duration::from_secs(3);
const SOURCE: &str = r#"
fn new_channel() -> Channel<int64> {
    let ch: Channel<int64> = Channel.Create(1);
    return ch;
}
fn worker(data: Channel<int64>, after: Channel<int64>, capture: Arc<int64>) {
    data.Send(capture.Get());
    Assert(after.TrySend(capture.Get()));
}
fn start(data: Channel<int64>, after: Channel<int64>, capture: Arc<int64>) -> Task {
    return Task.Launch(worker, data, after, capture);
}
fn stock_send(data: Channel<int64>, value: int64) { data.Send(value); }
fn read(data: Channel<int64>) -> int64 { return data.ReceiveOr(-1); }
fn close_channel(data: Channel<int64>) { data.Close(); }
fn cancelled(task: Task) -> bool { return task.IsDone() && task.IsCancelled(); }
fn fail() { Assert(false); }
"#;

fn task_id(value: &Value) -> i64 {
    let Value::Obj(object) = value else { panic!("expected real fixture Task") };
    let object = object.borrow();
    assert_eq!(object.key, Obj::TASK_KEY);
    object.fields.iter().find_map(|(name, value)| match (name.as_str(), value) {
        ("id", Value::Int(id)) => Some(*id),
        _ => None,
    }).unwrap()
}

fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let stop = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < stop, "{what}");
        std::thread::yield_now();
    }
}

fn first_error(vm: &mut Vm<crate::host::StdHost>) -> Diagnostic {
    let original = vm.call_function(0, "fail", vec![], Span::default()).unwrap_err()
        .diagnostic(vm.project().unwrap());
    assert_eq!(original.message, "runtime error: assertion failed");
    original
}

fn exercise(close_before_commit: bool) {
    let mut vm = loaded(SOURCE);
    install_single_worker(&mut vm);
    // No worker authority is installed in this comparison VM. Its ready
    // Send uses the existing stock push-growth path on a separate deque.
    let mut control = loaded(SOURCE);
    let legacy = call(&mut control, "new_channel", vec![]);
    let (legacy_id, len, backing, logical, closed) = probe_channel_backing(&legacy).unwrap();
    assert_eq!((len, backing, logical, closed), (0, 0, 1, false));
    call(&mut control, "stock_send", vec![legacy.clone(), Value::Int(47)]);
    let (same_legacy, len, stock_capacity, logical, closed) = probe_channel_backing(&legacy).unwrap();
    assert_eq!((same_legacy, len, logical, closed), (legacy_id, 1, 1, false));
    assert!(stock_capacity > 0);
    assert!(matches!(call(&mut control, "read", vec![legacy.clone()]), Value::Int(47)));
    assert!(matches!(call(&mut control, "read", vec![legacy]), Value::Int(-1)));

    let data = call(&mut control, "new_channel", vec![]);
    let after = call(&mut control, "new_channel", vec![]);
    let capture = Arc::new(Mutex::new(Shared::Int(7)));
    let (id, len, backing, logical, closed) = probe_channel_backing(&data).unwrap();
    assert_ne!(legacy_id, id);
    assert_eq!((len, backing, logical, closed), (0, 0, 1, false));
    let (ledger, scope, entry) = Ledger::test_scope();
    vm.ordinary_owner = Some(entry);
    let probe = ledger.observe_channel_wait(id, BlockingChannelWait::SendGrowth);
    let (report, result) = mpsc::channel();
    let mut closer = None;

    let observed = catch_unwind(AssertUnwindSafe(|| {
        let worker = call(&mut vm, "start",
            vec![data.clone(), after.clone(), Value::Arc(capture.clone())]);
        let worker_id = task_id(&worker);
        assert_eq!(probe.entered.recv_timeout(WAIT).unwrap(), worker_id);
        // The fence is consumed only by the real reserve branch. C is
        // released for this read; no fixture sends on this deque until the
        // original worker has passed the final gate and retired.
        assert_eq!(probe_channel_backing(&data), Some((id, 0, stock_capacity, 1, false)));
        assert!(ledger.snapshot().2.contains(&Event::Running(worker_id)));
        assert!(Arc::strong_count(&capture) > 1);
        let mut scope = Some(scope);
        let early = if close_before_commit { Some(first_error(&mut vm)) } else { None };
        if let Some(original) = early.clone() {
            let close = scope.take().unwrap();
            closer = Some(std::thread::spawn(move || {
                let _ = report.send(close.on_error(original, WAIT));
            }));
            until("own close flag was not published", || ledger.close_published());
        }
        probe.release.send(()).unwrap();
        probe.resumed.recv_timeout(WAIT).unwrap();

        if !close_before_commit {
            until("healthy growing sender did not retire", || {
                ledger.snapshot().2.contains(&Event::Retired(worker_id))
            });
            assert!(!ledger.close_published());
        }
        let original = early.unwrap_or_else(|| first_error(&mut vm));
        let drained = if close_before_commit {
            result.recv_timeout(WAIT).unwrap()
        } else {
            scope.take().unwrap().on_error(original.clone(), WAIT)
        };

        assert_eq!(drained.status, DrainStatus::Quiet);
        let [actual] = drained.diagnostics.as_slice() else {
            panic!("original root diagnostic was not preserved");
        };
        assert_eq!(actual.message, original.message);
        assert_eq!(actual.span, original.span);
        assert_eq!(actual.notes, original.notes);
        assert_eq!(actual.code, original.code);

        let (reserved, live, events) = ledger.snapshot();
        assert_eq!((reserved, live), (0, 0));
        if close_before_commit {
            let terminal = index(&events, Event::Terminal(worker_id, TaskOutcome::Cancelled));
            let body = index(&events, Event::BodyRetired(worker_id));
            assert!(body.max(terminal) < index(&events, Event::Retired(worker_id)));
            assert!(matches!(call(&mut control, "cancelled", vec![worker]), Value::Bool(true)));
        } else {
            assert_completed(&events, worker_id, Origin::Entry, None);
            assert!(matches!(call(&mut control, "cancelled", vec![worker]), Value::Bool(false)));
        }
        assert_eq!(Arc::strong_count(&capture), 1);
        let remaining = usize::from(!close_before_commit);
        assert_eq!(probe_channel_backing(&data), Some((id, remaining, stock_capacity, 1, false)));
        let want = if close_before_commit { -1 } else { 7 };
        for ch in [data.clone(), after.clone()] {
            let Value::Int(got) = call(&mut control, "read", vec![ch.clone()]) else {
                panic!("expected a scalar fixture value")
            };
            assert_eq!(got, want);
            assert!(matches!(call(&mut control, "read", vec![ch]), Value::Int(-1)));
        }
        call(&mut control, "stock_send", vec![data.clone(), Value::Int(99)]);
        assert!(matches!(call(&mut control, "read", vec![data.clone()]), Value::Int(99)));
    }));
    drop(probe);
    call(&mut control, "close_channel", vec![data]);
    if let Some(thread) = closer {
        until("fixture close controller did not finish", || thread.is_finished());
        thread.join().unwrap();
    }
    until("fixture worker did not release", || {
        let (reserved, live, _) = ledger.snapshot();
        (reserved, live) == (0, 0)
    });
    finish(vm);
    observed.unwrap_or_else(|error| resume_unwind(error));
}

#[test]
fn owned_initial_channel_send_prepares_stock_growth_before_serialized_delivery() {
    exercise(false);
    exercise(true);
}
