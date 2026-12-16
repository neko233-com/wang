use super::*;
use std::time::{Duration, Instant};

pub(crate) struct Observer(Arc<TaskSlot>);

pub(crate) fn reserve(scheduler: u64, reservation: crate::scheduler::ordinary_ownership::Reservation)
    -> (i64, Arc<TaskCancellation>, crate::scheduler::ordinary_ownership::BodyReceipt, Observer)
{
    let (id, cancel, body) = create_producer_only_task_state(scheduler, reservation);
    // Only the local producer has the id. Pin before enqueue; ordinary numeric
    // observation is forbidden and terminal publication retires the index.
    let slot = task_record(id).expect("unsubmitted producer");
    (id, cancel, body.expect("bound producer"), Observer(slot))
}

pub(crate) fn complete(id: i64, n: i32) { task_finish_value(id, TaskValue::I32(n)); }
pub(crate) fn on_root_thread() -> bool { thread_id() == 1 }

impl Observer {
    pub(crate) fn wait(self, scheduler: u64, budget: Duration) -> Result<i32, &'static str> {
        let slot = self.0;
        if !on_root_thread() || slot.scheduler != scheduler {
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
                state.active_cancel.as_ref().ok_or("E_TYPED_TASK_STATE")?
                    .requested.store(true, Ordering::SeqCst);
                return Err("E_TYPED_TASK_TIMEOUT");
            }
            state = slot.finished.wait_timeout(state, left).map_err(|_| "E_TYPED_TASK_STATE")?.0;
        }
    }
}

#[test]
fn typed_observer_private_retired_and_bounded() {
    use crate::scheduler::ordinary_ownership::{Event, Ledger};
    for (case, expected) in [
        (0, Ok(i32::MIN)), (1, Ok(i32::MAX)), (2, Err("E_TYPED_TASK_CANCELLED")),
        (3, Err("E_TYPED_TASK_FAILED")), (4, Err("E_TYPED_TASK_STATE")),
        (5, Err("E_TYPED_TASK_TIMEOUT")), (6, Err("E_TYPED_TASK_OWNER")),
    ] {
        let (ledger, owner) = Ledger::test_entry();
        let (id, flag, body, observer) = reserve(31, owner.reserve().unwrap());
        assert!(observed_task_record(id).is_none());
        let weak = Arc::downgrade(&observer.0);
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
