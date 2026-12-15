//! A real ordinary Close and its root's close compete at the same commit gate.
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::{assert_completed, call, finish, index, install_single_worker, loaded, Event, Ledger, Origin, TaskOutcome};
use crate::builtins::probe_channel_backing;
use crate::scheduler::ordinary_ownership::{BlockingChannelWait, DrainStatus};
use crate::{Diagnostic, Span, Value};

const WAIT: Duration = Duration::from_secs(3);
const SOURCE: &str = r#"
fn queue() -> Channel<int64> {
    let ch: Channel<int64> = Channel.Create(2);
    Assert(ch.TrySend(0));
    Assert(ch.TrySend(41));
    return ch;
}

fn seal(ch: Channel<int64>) { ch.Close(); }

fn start(ch: Channel<int64>) -> Task {
    return Task.Launch(seal, ch);
}

fn checkPeer(ch: Channel<int64>, expectedClosed: bool) {
    AssertEq(ch.IsClosed(), expectedClosed);
    AssertEq(ch.Len(), 2);
    AssertEq(ch.ReceiveOr(-7), 0);
    AssertEq(ch.ReceiveOr(-7), 41);
    AssertEq(ch.ReceiveOr(-7), -7);
    // The channel is now empty, so a refused send cannot be due to capacity.
    AssertEq(ch.TrySend(88), !expectedClosed);
    if (!expectedClosed) {
        AssertEq(ch.ReceiveOr(-7), 88);
    }
    AssertEq(ch.Len(), 0);
    ch.Close();
    ch.Close();
    Assert(ch.IsClosed());
}
"#;

fn until(mut ready: impl FnMut() -> bool, failure: &str) {
    let end = Instant::now() + WAIT;
    while !ready() {
        assert!(Instant::now() < end, "{failure}");
        std::thread::yield_now();
    }
}

fn exercise(root_first: bool) {
    let mut worker_vm = loaded(SOURCE);
    install_single_worker(&mut worker_vm);
    let mut peer_vm = loaded(SOURCE);
    let queue = call(&mut peer_vm, "queue", Vec::new());
    let (id, len, backing, limit, closed) = probe_channel_backing(&queue).unwrap();
    assert_eq!((len, limit, closed), (2, 2, false));

    let (ledger, close, entry) = Ledger::test_scope();
    worker_vm.ordinary_owner = Some(entry);
    let mut scope = Some(close);
    let probe = ledger.observe_channel_wait(id, BlockingChannelWait::Close);
    let original = Diagnostic::error_code(
        None, Span::default(), "E_TEST_ROOT_CLOSE", "ordinary root requested drain",
    );
    let (report, result) = mpsc::channel();
    let mut closer = None;

    let check = catch_unwind(AssertUnwindSafe(|| {
        call(&mut worker_vm, "start", vec![queue.clone()]);
        let worker = probe.entered.recv_timeout(WAIT).expect("actual Close worker reached commit");
        let observed = ledger.snapshot().2;
        assert_eq!(
            observed.iter().filter(|event| matches!(event, Event::Bound(..))).count(),
            1,
        );
        assert!(observed.contains(&Event::Running(worker)));
        assert_eq!(probe_channel_backing(&queue), Some((id, len, backing, limit, false)));
        if root_first {
            let close = scope.take().unwrap();
            let diagnostic = original.clone();
            closer = Some(std::thread::spawn(move || {
                let _ = report.send(close.on_error(diagnostic, WAIT));
            }));
            until(|| ledger.close_published(), "actual root close did not publish");
        }

        probe.release.send(()).unwrap();
        probe.resumed.recv_timeout(WAIT).expect("Close precommit fence not released");
        let drained = if root_first {
            result.recv_timeout(WAIT).expect("root close did not return")
        } else {
            until(
                || ledger.snapshot().2.contains(&Event::Retired(worker)),
                "ordinary Close worker did not retire before the root",
            );
            assert!(!ledger.close_published());
            assert_eq!(probe_channel_backing(&queue), Some((id, len, backing, limit, true)));
            scope.take().unwrap().on_error(original.clone(), WAIT)
        };
        assert_eq!(drained.status, DrainStatus::Quiet);
        let [first] = drained.diagnostics.as_slice() else { panic!("expected only the first diagnostic") };
        assert_eq!(first.code, original.code);
        assert_eq!(first.message, original.message);
        assert_eq!(first.span, original.span);

        let (reserved, live, events) = ledger.snapshot();
        assert_eq!((reserved, live), (0, 0));
        if root_first {
            let terminal = index(&events, Event::Terminal(worker, TaskOutcome::Cancelled));
            let body = index(&events, Event::BodyRetired(worker));
            assert!(terminal.max(body) < index(&events, Event::Retired(worker)));
        } else {
            assert_completed(&events, worker, Origin::Entry, None);
        }
        assert_eq!(probe_channel_backing(&queue), Some((id, len, backing, limit, !root_first)));
        // A distinct, unowned peer observes the real FIFO and later send.
        call(&mut peer_vm, "checkPeer", vec![queue.clone(), Value::Bool(!root_first)]);
    }));

    // Releasing or disconnecting the fence is unconditional. The test never
    // leaves a worker waiting for a fixture that has stopped driving it.
    drop(probe);
    if let Some(thread) = closer {
        until(|| thread.is_finished(), "owned root-close controller did not finish");
        thread.join().unwrap();
    }
    until(|| {
        let (reserved, live, _) = ledger.snapshot();
        (reserved, live) == (0, 0)
    }, "ordinary Close worker did not retire");
    finish(worker_vm);
    check.unwrap_or_else(|failure| resume_unwind(failure));
}

#[test]
fn owned_channel_close_respects_root_commit_without_touching_peer_fifo() {
    exercise(true);
    exercise(false);
}
