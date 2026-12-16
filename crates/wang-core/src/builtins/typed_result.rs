use super::*;
use std::time::{Duration, Instant};

/// Wang's worker ID distinguishes worker roles, but every untagged
/// Rust thread starts with ID 1. The checked grant additionally binds
/// a real thread identity, private to this one execution.
#[derive(Clone, Copy)]
pub(crate) struct RootThread(std::thread::ThreadId);

impl RootThread {
    pub(crate) fn capture() -> Option<Self> {
        has_root_role().then(|| Self(std::thread::current().id()))
    }

    pub(crate) fn is_current(self) -> bool {
        has_root_role() && self.0 == std::thread::current().id()
    }
}

pub(crate) fn has_root_role() -> bool { thread_id() == 1 }

pub(crate) struct Observer {
    slot: Arc<TaskSlot>,
    owner: RootThread,
}

pub(crate) fn reserve(
    owner: RootThread, scheduler: u64,
    reservation: crate::scheduler::ordinary_ownership::Reservation,
) -> Option<(i64, Arc<TaskCancellation>, crate::scheduler::ordinary_ownership::BodyReceipt, Observer)> {
    if !owner.is_current() {
        return None; // the unbound reservation rolls back; no task or queue ticket
    }
    let (id, cancel, body) = create_producer_only_task_state(scheduler, reservation);
    // Only the local producer has the id. Pin before enqueue; ordinary numeric
    // observation is forbidden and terminal publication retires the index.
    let slot = task_record(id).expect("unsubmitted producer");
    Some((id, cancel, body.expect("bound producer"), Observer { slot, owner }))
}

pub(crate) fn complete(id: i64, n: i32) { task_finish_value(id, TaskValue::I32(n)); }

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) fn settle_checked_deadline(id: i64, outcome: crate::scheduler::typed_deadline::Terminal) {
    use crate::scheduler::typed_deadline::Terminal;
    let (outcome, value) = match outcome {
        Terminal::Completed(n) => (TaskOutcome::Completed, Some(TaskValue::I32(n))),
        Terminal::Failed(_) => (TaskOutcome::Failed, None),
        Terminal::Cancelled => (TaskOutcome::Cancelled, None),
    };
    // The private one-frame gate already chose cancellation versus commit.
    // Later scope close cannot retroactively cancel that decision.
    task_finish_with(id, value, |_, state| state.outcome = outcome);
}

impl Observer {
    pub(crate) fn wait(self, scheduler: u64, budget: Duration) -> Result<i32, &'static str> {
        self.wait_inner(scheduler, budget, true)
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn wait_checked_deadline_until(self, scheduler: u64, until: Instant) -> Result<i32, &'static str> {
        let Self { slot, owner } = self;
        if !owner.is_current() || slot.scheduler != scheduler {
            return Err("E_TYPED_TASK_OWNER");
        }
        loop {
            if Instant::now() >= until {
                return Err("E_TYPED_TASK_TIMEOUT");
            }
            match slot.state.try_lock() {
                Ok(state) => {
                    if !slot.scope_close.as_ref().and_then(std::sync::Weak::upgrade)
                        .is_some_and(|closed| !closed.load(Ordering::SeqCst))
                    {
                        return Err("E_TYPED_TASK_OWNER");
                    }
                    if let Some(status) = state.terminal {
                        if Instant::now() >= until {
                            return Err("E_TYPED_TASK_TIMEOUT");
                        }
                        return match (status, state.return_value) {
                            (TaskOutcome::Completed, Some(TaskValue::I32(n))) => Ok(n),
                            (TaskOutcome::Failed, None) => Err("E_TYPED_TASK_FAILED"),
                            (TaskOutcome::Cancelled, None) => Err("E_TYPED_TASK_CANCELLED"),
                            _ => Err("E_TYPED_TASK_STATE"),
                        };
                    }
                }
                Err(std::sync::TryLockError::WouldBlock) => {}
                Err(std::sync::TryLockError::Poisoned(_)) => return Err("E_TYPED_TASK_STATE"),
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("E_TYPED_TASK_TIMEOUT");
            }
            // Only the root retries; no worker ownership or arbitrary
            // timeout callback can escape the exact staged scope.
            std::thread::sleep(left.min(Duration::from_millis(1)));
        }
    }

    fn wait_inner(self, scheduler: u64, budget: Duration, notify_legacy: bool) -> Result<i32, &'static str> {
        let Self { slot, owner } = self;
        if !owner.is_current() || slot.scheduler != scheduler {
            return Err("E_TYPED_TASK_OWNER");
        }
        let start = Instant::now();
        let mut state = slot.state.lock().map_err(|_| "E_TYPED_TASK_STATE")?;
        loop {
            if !slot.scope_close.as_ref().and_then(std::sync::Weak::upgrade)
                .is_some_and(|closed| !closed.load(Ordering::SeqCst))
            {
                return Err("E_TYPED_TASK_OWNER");
            }
            if let Some(outcome) = state.terminal {
                return match (outcome, state.return_value) {
                    (TaskOutcome::Completed, Some(TaskValue::I32(n))) => Ok(n),
                    (TaskOutcome::Failed, None) => Err("E_TYPED_TASK_FAILED"),
                    (TaskOutcome::Cancelled, None) => Err("E_TYPED_TASK_CANCELLED"),
                    _ => Err("E_TYPED_TASK_STATE"),
                };
            }
            let left = budget.saturating_sub(start.elapsed());
            if left.is_zero() {
                if notify_legacy {
                    state.active_cancel.as_ref().ok_or("E_TYPED_TASK_STATE")?
                        .requested.store(true, Ordering::SeqCst);
                }
                return Err("E_TYPED_TASK_TIMEOUT");
            }
            state = slot.finished.wait_timeout(state, left).map_err(|_| "E_TYPED_TASK_STATE")?.0;
        }
    }
}

#[test]
fn typed_physical_root_owns_admission_observation_and_timeout_request() {
    use crate::scheduler::ordinary_ownership::{Event, Ledger};

    const SCHEDULER: u64 = 832;
    let root = RootThread::capture().expect("owner is not a Wang worker");
    let (ledger, entry) = Ledger::test_entry();
    let (ready_id, ready_cancel, ready_body, ready) =
        reserve(root, SCHEDULER, entry.reserve().unwrap()).unwrap();
    let (live_id, live_cancel, live_body, live) =
        reserve(root, SCHEDULER, entry.reserve().unwrap()).unwrap();
    ready_body.reject_offer(); // deterministic private state, not a worker dispatch
    live_body.reject_offer();
    complete(ready_id, i32::MIN);
    let unbound = entry.reserve().unwrap();

    // An unrelated ambient Rust thread is also given Wang ID 1; that
    // role and the matching scheduler must not grant it this observer.
    let foreign = std::thread::spawn(move || {
        assert_eq!(thread_id(), 1);
        assert!(!root.is_current());
        let admission = reserve(root, SCHEDULER, unbound).is_none();
        let settled = ready.wait(SCHEDULER, Duration::ZERO);
        let pending = live.wait(SCHEDULER, Duration::ZERO);
        (admission, settled, pending)
    }).join().unwrap();
    assert_eq!(foreign, (true, Err("E_TYPED_TASK_OWNER"), Err("E_TYPED_TASK_OWNER")));
    assert!(!ready_cancel.is_cancelled());
    assert!(!live_cancel.is_cancelled());
    assert_eq!(super::probe_scope(live_id), (0, false, false));
    let (reserved, active, events) = ledger.snapshot();
    assert_eq!((reserved, active), (0, 2));
    assert_eq!(events.iter().filter(|event| matches!(event, Event::Bound(..))).count(), 2);
    assert_eq!(events.iter().filter(|event| matches!(event, Event::Terminal(..))).count(), 1);
    complete(live_id, i32::MAX);
    drop((ready_body, live_body));

    let (owner_id, _, owner_body, owner) =
        reserve(root, SCHEDULER, entry.reserve().unwrap()).unwrap();
    owner_body.reject_offer();
    complete(owner_id, i32::MIN);
    assert_eq!(owner.wait(SCHEDULER, Duration::ZERO), Ok(i32::MIN));
    drop(owner_body);
    let (reserved, active, events) = ledger.snapshot();
    assert_eq!((reserved, active), (0, 0));
    assert_eq!(events.iter().filter(|event| matches!(event, Event::Terminal(_, TaskOutcome::Completed))).count(), 3);
    assert_eq!(events.iter().filter(|event| matches!(event, Event::Retired(_))).count(), 3);
}

#[test]
fn typed_observer_private_retired_and_bounded() {
    use crate::scheduler::ordinary_ownership::{Event, Ledger};
    let root = RootThread::capture().unwrap();
    for (case, expected) in [
        (0, Ok(i32::MIN)), (1, Ok(i32::MAX)), (2, Err("E_TYPED_TASK_CANCELLED")),
        (3, Err("E_TYPED_TASK_FAILED")), (4, Err("E_TYPED_TASK_STATE")),
        (5, Err("E_TYPED_TASK_TIMEOUT")), (6, Err("E_TYPED_TASK_OWNER")),
    ] {
        let (ledger, owner) = Ledger::test_entry();
        let (id, flag, body, observer) = reserve(root, 31, owner.reserve().unwrap()).unwrap();
        assert!(observed_task_record(id).is_none());
        let weak = Arc::downgrade(&observer.slot);
        body.reject_offer(); // private state harness; real queue covered separately
        match case {
            0 => complete(id, i32::MIN),
            1 => complete(id, i32::MAX),
            2 => { flag.requested.store(true, Ordering::SeqCst); complete(id, 1); }
            3 => { task_mark_failed(id); complete(id, 1); }
            4 => task_finish(id),
            5 | 6 => {}
            _ => unreachable!(),
        }
        assert_eq!(observer.wait(if case == 6 { 32 } else { 31 }, Duration::ZERO), expected);
        if case == 5 { assert!(flag.is_cancelled()); }
        task_finish(id);
        drop(body);
        assert!(weak.upgrade().is_none());
        let (reserved, active, events) = ledger.snapshot();
        assert_eq!((reserved, active), (0, 0));
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Terminal(_, _))).count(), 1);
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Retired(_))).count(), 1);
    }
}
