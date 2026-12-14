//! Split the ordinary entry call from the final scheduler wait. The source
//! and the delivered frame are unchanged. No hook runs in production.
use super::*;
use crate::builtins::{probe_task_registry, ResumeJoin, TaskOutcome};

const SOURCE: &str = include_str!("../../../tests/support/typed_unit_scope.wang.txt");

type Snapshot = ((usize, usize, usize, usize), usize, usize);

fn snapshot(pool: &Scheduler) -> Snapshot {
    (
        probe_task_registry(pool.identity()),
        pool.state.pending.load(Ordering::SeqCst),
        pool.resumable.load(Ordering::SeqCst),
    )
}

// Transfer, never duplicate, the worker's real queue item. A timeout,
// assertion, or disconnected observer must also return ownership.
struct Parked {
    pool: Arc<Scheduler>,
    work: Option<Work>,
}

impl Drop for Parked {
    fn drop(&mut self) {
        if let Some(work) = self.work.take() {
            self.pool.enqueue(work);
        }
    }
}

struct Observer {
    pool: Arc<Scheduler>,
    before: Option<Snapshot>,
    receipt: Option<mpsc::Receiver<Parked>>,
    output: String,
    errors: String,
}

impl crate::Host for Observer {
    fn print(&mut self, text: &str) {
        self.output.push_str(text);
        if text != "main-return before scope\n" || self.receipt.is_some() {
            return;
        }

        // This marker is *before* the final gate.Send, not proof of return.
        // One worker is gated. The other first finishes the announcing
        // frame, then holds the dequeue lock before allowing Send to run.
        let (armed, ack) = mpsc::channel();
        let (tx, rx) = mpsc::channel();
        self.receipt = Some(rx);
        let pool = self.pool.clone();
        self.pool.enqueue(Work::Probe(Box::new(move || {
            let work = {
                let Ok(queue) = pool.rx.lock() else { return };
                if armed.send(()).is_err() {
                    return;
                }
                let Ok(work) = queue.recv_timeout(TIMEOUT) else {
                    return;
                };
                work
            };
            let parked = Parked {
                pool: pool.clone(),
                work: Some(work),
            };
            // Only the now unblocked target worker can dequeue this fence.
            // Its ordinary finish guard must retire before we count tickets.
            let (retired, done) = mpsc::channel();
            pool.enqueue(Work::Probe(Box::new(move || {
                let _ = retired.send(());
            })));
            if done.recv_timeout(TIMEOUT).is_ok() {
                let _ = tx.send(parked);
            }
        })));
        if ack.recv_timeout(TIMEOUT).is_ok() {
            self.before = Some(snapshot(&self.pool));
        }
    }

    fn eprint(&mut self, text: &str) {
        self.errors.push_str(text);
    }

    fn now_ms(&mut self) -> i64 {
        0
    }
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_scoped_composition_main_returns_with_a_live_registered_leaf() {
    let p = build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let drain = p.async_drain.as_deref().unwrap();
    let pool = Scheduler::new(2, Arc::default());
    assert_eq!(pool.workers.load(Ordering::SeqCst), 2);
    let mut vm = Vm::new(Observer {
        pool: pool.clone(),
        before: None,
        receipt: None,
        output: String::new(),
        errors: String::new(),
    });
    vm.attach_scheduler(pool.clone());
    vm.load(p.clone(), false).unwrap();

    // The same call used by Vm::run_inner, without its immediate join.
    // Nothing may release the delivery until the Wang function returns.
    let result = vm
        .call_function(p.entry, "main", vec![], Span::default())
        .unwrap();
    assert!(matches!(result, crate::value::Value::Void));
    let host = vm.host();
    let parked = host
        .receipt
        .take()
        .expect("missing gate marker")
        .recv_timeout(TIMEOUT)
        .expect("worker did not transfer a real delivery");
    assert_eq!(host.before, Some(((4, 19, 2, 0), 2, 1)));
    assert_eq!(host.errors, "");
    assert_eq!(
        host.output,
        concat!(
            "parent drained child\nparent woke dormant child\ntoken woke dormant child\n",
            "failure propagated without cancelling sibling\nancestor join delivered false\n",
            "main-return before scope\n"
        )
    );
    let Some(Work::Resumed(
        frame,
        ResumeDelivery::Ready(ResumeJoin::Terminal(TaskOutcome::Completed)),
    )) = parked.work.as_ref()
    else {
        panic!("expected the nested Ready, not a replacement wake")
    };
    assert!(Arc::ptr_eq(&frame.program, &p));
    assert!(Arc::ptr_eq(&frame.ticket.0, &pool));
    assert_eq!(
        format!("m{}::{}", frame.module, frame.name),
        drain.leaf_key()
    );
    assert_eq!(frame.pc, crate::ir::ResumePc::FIRST);
    assert!(frame.awaits_unit() && frame.targets[0].is_some());
    let Some(SendValue::Handle { name, id }) = &frame.captures[0] else {
        panic!("missing target")
    };
    assert_eq!(name, "Task");
    assert_eq!(probe_scope(*id), (0, true, true));
    assert_eq!(probe_resume(*id), (0, false, false));
    let leaf = frame.id;
    assert_eq!(probe_scope(leaf), (0, false, false));
    // The ordinary scope and the resumed parent still owe publication to
    // their child, despite the target and the main body both finishing.
    assert_eq!(snapshot(&pool), ((3, 20, 2, 0), 1, 1));

    drop(parked);
    pool.wait();
    assert_eq!(probe_scope(leaf), (0, true, true));
    assert_eq!(probe_resume(leaf), (0, false, false));
    assert_eq!(snapshot(&pool), ((0, 23, 0, 0), 0, 0));
    assert_eq!(pool.workers.load(Ordering::SeqCst), 2);
}
