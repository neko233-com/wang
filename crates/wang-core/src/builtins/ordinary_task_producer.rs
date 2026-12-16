//! Exact scheduler custody for ordinary VM workers. An observer's numeric
//! lookup and the pre-existing registry retention policy are not producer authority.
use super::*;

/// This pin is minted for one queue offer, moves with its body/parked
/// continuation, and cannot be reconstructed by a Wang observer.
pub(crate) struct Producer {
    id: i64,
    slot: Arc<TaskSlot>,
}

impl Producer {
    pub(crate) fn pin(id: i64, scheduler: u64, cancel: &Arc<TaskCancellation>) -> Self {
        let slot = task_record(id).expect("ordinary task created before its queue offer");
        {
            let task = slot.state.lock().expect("ordinary task state");
            assert_eq!(slot.scheduler, scheduler, "scheduler of ordinary task offer");
            assert!(task.active_cancel.as_ref().is_some_and(|current| Arc::ptr_eq(current, cancel)),
                "exact cancellation record of ordinary task offer");
        }
        Self { id, slot }
    }

    pub(crate) fn complete(self) { self.finish(TaskBodyExit::Completed); }
    pub(crate) fn fail(self) { self.finish(TaskBodyExit::WorkerFailed); }
    pub(crate) fn refuse(self) { self.finish(TaskBodyExit::Refused); }

    fn finish(self, exit: TaskBodyExit) {
        task_finish_slot_with_body(Some(self.id), Some(self.slot), None, exit, |_, _| {});
    }
}
