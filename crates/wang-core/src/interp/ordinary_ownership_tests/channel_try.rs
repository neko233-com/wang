//! True ordinary-worker precommit fences. Root close never grants channel ownership.
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::{assert_completed, call, finish, index, install_single_worker, loaded, Event, Ledger, Origin, TaskOutcome};
use crate::builtins::probe_channel_backing;
use crate::host::StdHost;
use crate::scheduler::ordinary_ownership::{BlockingChannelWait, DrainStatus};
use crate::value::Obj;
use crate::{Diagnostic, Span, Value, Vm};

const WAIT: Duration = Duration::from_secs(3);
const SOURCE: &str = r#"
fn queue() -> Channel<int64> {
    let ch: Channel<int64> = Channel.Create(2);
    return ch;
}
fn worker(ch: Channel<int64>) { CHECKED_OPERATION; }
fn start(ch: Channel<int64>) -> Task { return Task.Launch(worker, ch); }
fn cancel_worker(task: Task) -> bool { return task.Cancel(); }
fn enqueue(ch: Channel<int64>, n: int64) { Assert(ch.TrySend(n)); }
fn next(ch: Channel<int64>) -> int64 { return ch.ReceiveOr(-7); }
"#;

#[derive(Clone, Copy, Debug)]
enum Ready {
    ExtendSend,
    SpareSend,
    TryReceive,
    TryRecv,
    ReceiveOr,
}

impl Ready {
    fn is_send(self) -> bool {
        matches!(self, Self::ExtendSend | Self::SpareSend)
    }

    fn method(self) -> &'static str {
        match self {
            Self::ExtendSend | Self::SpareSend => "ch.TrySend(7)",
            Self::TryReceive => "ch.TryReceive()",
            Self::TryRecv => "ch.TryRecv()",
            Self::ReceiveOr => "ch.ReceiveOr(-9)",
        }
    }

    fn probe(self) -> BlockingChannelWait {
        if self.is_send() { BlockingChannelWait::TrySend } else { BlockingChannelWait::TryReceive }
    }
}

fn task_id(task: &Value) -> i64 {
    let Value::Obj(obj) = task else { panic!("a real worker Task must be published") };
    let obj = obj.borrow();
    assert_eq!(obj.key, Obj::TASK_KEY);
    obj.fields.iter().find_map(|(name, value)| match (name.as_str(), value) {
        ("id", Value::Int(id)) => Some(*id),
        _ => None,
    }).unwrap()
}

fn until(mut condition: impl FnMut() -> bool, message: &str) {
    let deadline = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < deadline, "{message}");
        std::thread::yield_now();
    }
}

#[derive(Clone, Copy)]
enum BeforeDelivery {
    Nothing,
    CloseRoot,
    CancelWorker,
}

fn exercise(operation: Ready, control: BeforeDelivery) {
    let close_first = matches!(control, BeforeDelivery::CloseRoot);
    let cancel_first = matches!(control, BeforeDelivery::CancelWorker);
    let reject_delivery = close_first || cancel_first;
    let source = SOURCE.replace("CHECKED_OPERATION", operation.method());
    let mut vm = loaded(&source);
    install_single_worker(&mut vm);
    let mut peer = loaded(&source);
    let queue = call(&mut peer, "queue", Vec::new());
    let enqueue = |peer: &mut Vm<StdHost>, n: i64| call(peer, "enqueue", vec![queue.clone(), Value::Int(n)]);
    let next = |peer: &mut Vm<StdHost>| {
        let Value::Int(n) = call(peer, "next", vec![queue.clone()]) else {
            panic!("expected a real scalar from the control VM");
        };
        n
    };

    let (id, len, capacity, limit, closed) = probe_channel_backing(&queue).unwrap();
    assert_eq!((len, capacity, limit, closed), (0, 0, 2, false));
    match operation {
        Ready::ExtendSend => {}
        Ready::SpareSend => {
            enqueue(&mut peer, 99);
            assert_eq!(next(&mut peer), 99);
            let (_, len, backing, _, _) = probe_channel_backing(&queue).unwrap();
            assert_eq!(len, 0);
            assert!(backing > 0);
        }
        _ => {
            enqueue(&mut peer, 0);
            enqueue(&mut peer, 41);
        }
    }
    let (_, before_len, before_backing, _, _) = probe_channel_backing(&queue).unwrap();

    let (ledger, scope, entry) = Ledger::test_scope();
    vm.ordinary_owner = Some(entry);
    let mut scope = Some(scope);
    let probe = ledger.observe_channel_wait(id, operation.probe());
    let diagnostic = Diagnostic::error_code(None, Span::default(), "E_TEST_ROOT_CLOSE", "ordinary root requested drain");
    let (report, result) = mpsc::channel();
    let mut closer = None;
    let observed = catch_unwind(AssertUnwindSafe(|| {
        let worker = call(&mut vm, "start", vec![queue.clone()]);
        let worker_id = task_id(&worker);
        assert_eq!(probe.entered.recv_timeout(WAIT).unwrap(), worker_id);
        assert!(ledger.snapshot().2.contains(&Event::Running(worker_id)));
        let (observed_id, ready_len, ready_backing, observed_limit, closed) =
            probe_channel_backing(&queue).unwrap();
        assert_eq!((observed_id, ready_len, observed_limit, closed), (id, before_len, limit, false));
        if matches!(operation, Ready::ExtendSend) {
            assert!(ready_backing > before_backing && ready_backing > ready_len);
        } else {
            assert_eq!(ready_backing, before_backing);
        }
        if close_first {
            let close = scope.take().unwrap();
            let error = diagnostic.clone();
            closer = Some(std::thread::spawn(move || {
                let _ = report.send(close.on_error(error, WAIT));
            }));
            until(|| ledger.close_published(), "owning root did not publish close");
        } else if cancel_first {
            assert!(!ledger.close_published());
            assert!(matches!(
                call(&mut peer, "cancel_worker", vec![worker.clone()]),
                Value::Bool(true)
            ));
        }
        probe.release.send(()).unwrap();
        probe.resumed.recv_timeout(WAIT).unwrap();

        let drained = if close_first {
            result.recv_timeout(WAIT).unwrap()
        } else {
            until(
                || ledger.snapshot().2.contains(&Event::Retired(worker_id)),
                "actual transfer did not retire before close",
            );
            assert!(!ledger.close_published());
            scope.take().unwrap().on_error(diagnostic.clone(), WAIT)
        };
        assert_eq!(drained.status, DrainStatus::Quiet);
        let [original] = drained.diagnostics.as_slice() else { panic!("missing first diagnostic") };
        assert_eq!(original.message, diagnostic.message);
        assert_eq!(original.code, diagnostic.code);
        assert_eq!(original.span, diagnostic.span);

        let (reserved, live, events) = ledger.snapshot();
        assert_eq!((reserved, live), (0, 0));
        assert_eq!(events.iter().filter(|event| matches!(event, Event::Bound(..))).count(), 1);
        if reject_delivery {
            let terminal = index(&events, Event::Terminal(worker_id, TaskOutcome::Cancelled));
            let body = index(&events, Event::BodyRetired(worker_id));
            assert!(terminal.max(body) < index(&events, Event::Retired(worker_id)));
        } else {
            assert_completed(&events, worker_id, Origin::Entry, None);
        }

        // An unrelated VM sees the real queue, not a worker log or a guessed outcome.
        let remaining = match (operation.is_send(), reject_delivery) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 1,
        };
        assert_eq!(probe_channel_backing(&queue), Some((id, remaining, ready_backing, limit, false)));
        match (operation.is_send(), reject_delivery) {
            (true, true) => {}
            (true, false) => assert_eq!(next(&mut peer), 7),
            (false, true) => {
                assert_eq!(next(&mut peer), 0);
                assert_eq!(next(&mut peer), 41);
            }
            (false, false) => assert_eq!(next(&mut peer), 41),
        }
        assert_eq!(next(&mut peer), -7);
        enqueue(&mut peer, 88);
        assert_eq!(next(&mut peer), 88);
    }));

    // Disconnect any unobserved fixture fence; never leave the worker stranded.
    drop(probe);
    if let Some(thread) = closer {
        until(|| thread.is_finished(), "root close controller did not finish");
        thread.join().unwrap();
    }
    until(|| {
        let (reserved, live, _) = ledger.snapshot();
        (reserved, live) == (0, 0)
    }, "fixture worker did not retire after delivery");
    finish(vm);
    observed.unwrap_or_else(|failure| resume_unwind(failure));
}

#[test]
fn owned_try_channel_send_close_first_retains_empty_queue_with_and_without_growth() {
    exercise(Ready::ExtendSend, BeforeDelivery::CloseRoot);
    exercise(Ready::SpareSend, BeforeDelivery::CloseRoot);
}

#[test]
fn owned_try_channel_receive_close_first_retains_zero_and_the_next_payload() {
    for operation in [Ready::TryReceive, Ready::TryRecv, Ready::ReceiveOr] {
        exercise(operation, BeforeDelivery::CloseRoot);
    }
}

#[test]
fn owned_try_channel_committed_transfers_survive_later_close_exactly_once() {
    for operation in [Ready::ExtendSend, Ready::SpareSend, Ready::TryReceive, Ready::TryRecv, Ready::ReceiveOr] {
        exercise(operation, BeforeDelivery::Nothing);
    }
}

#[test]
fn owned_ready_channel_honors_task_cancel_before_delivery_without_root_close() {
    exercise(Ready::SpareSend, BeforeDelivery::CancelWorker);
    exercise(Ready::TryReceive, BeforeDelivery::CancelWorker);
}
