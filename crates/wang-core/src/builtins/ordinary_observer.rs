//! Closed proof of a future VM Task carrier. No Wang value, numeric public
//! lookup, native ABI, source dispatcher or archive can mint these observers.

use super::*;
use crate::{checker::CheckedProject, scheduler::Scheduler};

struct Producer {
    slot: Arc<TaskSlot>,
    terminal: bool,
    delivery_retired: bool,
}

fn producers() -> &'static Mutex<HashMap<i64, Producer>> {
    static INDEX: OnceLock<Mutex<HashMap<i64, Producer>>> = OnceLock::new();
    INDEX.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Only the internal producer/parent path can acquire an indexed pin. A
/// live observer remains useful after unlink, without consulting any index.
pub(crate) fn producer_slot(id: i64) -> Option<Arc<TaskSlot>> {
    producers().lock().expect("observer prototype index")
        .get(&id).map(|entry| entry.slot.clone())
}

fn acknowledge(slot: &Arc<TaskSlot>, terminal: bool) {
    let id = slot.private_observer.expect("exact private managed producer");
    let removed = {
        let mut index = producers().lock().expect("observer prototype index");
        let entry = index.get_mut(&id).expect("managed producer awaits exact acknowledgments");
        assert!(Arc::ptr_eq(&entry.slot, slot));
        let flag = if terminal { &mut entry.terminal } else { &mut entry.delivery_retired };
        assert!(!std::mem::replace(flag, true), "duplicate producer receipt");
        if entry.terminal && entry.delivery_retired { index.remove(&id) } else { None }
    };
    // No TaskSlot or parent destructor runs under the private index.
    drop(removed);
}

pub(super) fn terminal_published(slot: &Arc<TaskSlot>) {
    acknowledge(slot, true);
}

pub(crate) fn delivery_retired(slot: &Arc<TaskSlot>) {
    acknowledge(slot, false);
}

#[derive(Clone)]
struct Observer(Arc<TaskSlot>);

impl Observer {
    fn completed(&self) -> Option<TaskOutcome> {
        self.0.state.lock().expect("observer state").terminal
    }

    fn wait(
        &self, until: Instant, waiting: std::sync::mpsc::SyncSender<()>,
    ) -> Option<TaskOutcome> {
        let mut state = self.0.state.lock().expect("observer state");
        // Holds only the exact observer pin and its task gate; this
        // single-slot witness cannot wait for the root or own a worker.
        waiting.try_send(()).expect("bounded fixture witness");
        loop {
            if let Some(terminal) = state.terminal {
                return Some(terminal);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            state = self.0.finished.wait_timeout(state, left).expect("observer wait").0;
        }
    }
}

/// An unoffered private producer is not a worker. Dropping it publishes
/// Failed using the ordinary state path and discharges only its own offer.
struct Pending {
    id: i64,
    original: Option<(Arc<TaskSlot>, Arc<TaskCancellation>)>,
}

impl Pending {
    fn reserve(queue: &Arc<Scheduler>, parent: Option<&Observer>) -> Option<(Self, Observer)> {
        let parent = if let Some(parent) = parent {
            let id = parent.0.private_observer?;
            if parent.0.scheduler != queue.identity() ||
                !Arc::ptr_eq(&producer_slot(id)?, &parent.0)
            {
                return None;
            }
            Some(link_task_parent(Some(id))?)
        } else {
            None
        };
        let id = next_task_id();
        let (mut slot, cancel) = task_slot_parts(None, parent, queue.identity(), None, None, false);
        Arc::get_mut(&mut slot).expect("before private publication").private_observer = Some(id);
        assert!(producers().lock().expect("observer prototype index").insert(id, Producer {
            slot: slot.clone(), terminal: false, delivery_retired: false,
        }).is_none(), "unique private producer identity");
        Some((Self { id, original: Some((slot.clone(), cancel)) }, Observer(slot)))
    }

    fn submit(
        mut self, queue: &Arc<Scheduler>, program: Arc<CheckedProject>, name: &str,
        args: Vec<SendValue>,
    ) {
        let (slot, _) = self.original.as_ref().expect("one worker offer");
        assert_eq!(slot.scheduler, queue.identity());
        let (_, cancel) = self.original.take().expect("consume one worker offer");
        queue.submit_task(program, 0, name.into(), args, self.id, cancel, false, None, None);
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some((slot, cancel)) = self.original.take() {
            drop(cancel);
            task_mark_failed(self.id);
            task_finish(self.id);
            delivery_retired(&slot);
        }
    }
}

#[test]
fn ordinary_vm_observer_cohort_releases_after_exact_alias_waiter_parent_and_dispatch() {
    use crate::host::StdHost;
    use crate::scheduler::OwnedScheduler;
    use std::sync::mpsc;
    use std::thread;

    const BOUND: Duration = Duration::from_secs(5);
    let program = crate::driver::build_sources("main.wang", &[("main.wang".into(), r#"
        fn parent() {}
        fn child(ready: Channel<int64>, gate: Channel<int64>) {
            Assert(ready.TrySend(73));
            let n = gate.Receive();
            AssertEq(n, 17);
            Assert(ready.TrySend(n));
        }
        fn channel() -> Channel<int64> { return Channel.Create(2); }
        fn release(gate: Channel<int64>) { Assert(gate.TrySend(17)); }
        fn close(gate: Channel<int64>) { gate.Close(); }
        fn main() {}
    "#.into())]).expect("checked ordinary bodies");
    let pool = OwnedScheduler::new(1, Arc::new(FsGrants::default()));
    let queue = crate::scheduler::SchedulerBinding::Owned(pool);
    let dispatch = queue.queue().clone();
    let mut control = Vm::new(StdHost::new());
    control.load(program.clone(), false).expect("checked original source");
    let ready = control.run_function(0, "channel", vec![]).unwrap();
    let gate = control.run_function(0, "channel", vec![]).unwrap();
    let (parent_offer, parent) = Pending::reserve(&dispatch, None).unwrap();
    let (child_offer, child) = Pending::reserve(&dispatch, Some(&parent)).unwrap();
    let parent_id = parent_offer.id;
    let child_id = child_offer.id;
    let original = Arc::downgrade(&parent.0);
    let child_original = Arc::downgrade(&child.0);
    let (legacy, legacy_cancellation) = create_task_state(None, None, dispatch.identity());
    drop(legacy_cancellation);
    task_finish(legacy);
    let legacy_original = observed_task_record(legacy).unwrap();
    let raw_denied = observed_task_record(parent_id).is_none() &&
        task_slot(parent_id, 0, Span::default()).is_err();

    // Actual FIFO worker, not a synthetic task_finish call. The child's
    // source marker proves the parent's turn has physically yielded the
    // only worker while its structured child is still pending.
    parent_offer.submit(&dispatch, program.clone(), "parent", vec![]);
    child_offer.submit(&dispatch, program, "child", vec![
        SendValue::from_value(&ready).unwrap(), SendValue::from_value(&gate).unwrap(),
    ]);
    let ready_slot = channel_slot(handle_id(&ready, Obj::CHANNEL_KEY).unwrap()).unwrap();
    let ready_state = ready_slot.state.lock().unwrap();
    let (ready_state, _) = ready_slot.ready.wait_timeout_while(ready_state, BOUND, |state| {
        state.queue.is_empty() && !state.closed
    }).unwrap();
    let child_reached_gate = matches!(ready_state.queue.front(), Some(SendValue::Int(73)));
    drop(ready_state);
    let parent_waits_for_child = {
        let state = parent.0.state.lock().unwrap();
        state.body_finished && state.children == 1 && state.terminal.is_none()
    };

    let waiter = parent.clone();
    let surviving_alias = parent.clone();
    let same_allocation = Arc::ptr_eq(&parent.0, &waiter.0) && Arc::ptr_eq(&parent.0, &surviving_alias.0);
    let (entered, at_wait) = mpsc::sync_channel(1);
    let proof = thread::scope(|scope| {
        let (seen, seen_result) = mpsc::sync_channel(1);
        let (release_waiter, leave) = mpsc::sync_channel(1);
        let waiter = scope.spawn(move || {
            let observed = waiter.wait(Instant::now() + BOUND, entered);
            seen.try_send(observed).expect("selected result receipt");
            // Retain the actual waiter pin even after notification until
            // the verifier checks all producer and observer teardown.
            let _ = leave.recv_timeout(BOUND);
            drop(waiter);
            observed
        });
        let started = at_wait.recv_timeout(BOUND).is_ok();
        drop(parent);
        let released = control.run_function(0, "release", vec![gate.clone()]).is_ok();
        if !released {
            let _ = control.run_function(0, "close", vec![gate.clone()]);
        }
        let observed = seen_result.recv_timeout(BOUND);
        let crate::scheduler::SchedulerBinding::Owned(pool) = queue else { unreachable!() };
        let reaped = pool.finish();
        let result_again = surviving_alias.completed();
        let no_producer_index = producer_slot(parent_id).is_none() && producer_slot(child_id).is_none();
        let did_real_work = matches!(
            ready_slot.state.lock().unwrap().queue.back(), Some(SendValue::Int(17))
        );
        drop(surviving_alias);
        let waiter_is_last = original.strong_count() == 1;
        let released_waiter = release_waiter.try_send(()).is_ok();
        (started, released, observed, reaped, result_again, no_producer_index,
            did_real_work, waiter_is_last, released_waiter, waiter.join().unwrap())
    });
    let (wait_started, release_ok, observed, reaped, result_again, no_producer_index,
        did_real_work, waiter_is_last, released_waiter, actual_waiter) = proof;
    let child_terminal = child.completed();
    drop(child);
    let no_strong_owners = original.upgrade().is_none() && child_original.upgrade().is_none();
    let untouched = observed_task_record(legacy).is_some_and(|slot| Arc::ptr_eq(&slot, &legacy_original));
    let removed = task_table().lock().unwrap().remove(&legacy);
    drop((removed, legacy_original));

    assert!(raw_denied && same_allocation && child_reached_gate && parent_waits_for_child);
    assert!(wait_started && release_ok);
    assert_eq!(observed.unwrap(), Some(TaskOutcome::Completed));
    assert_eq!(actual_waiter, Some(TaskOutcome::Completed));
    assert!(did_real_work && waiter_is_last && released_waiter);
    assert_eq!(result_again, Some(TaskOutcome::Completed));
    assert_eq!(child_terminal, Some(TaskOutcome::Completed));
    assert_eq!(reaped, Some((1, 0)));
    assert!(no_producer_index && no_strong_owners && untouched);
}
