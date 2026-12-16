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

    pub(crate) fn finish(self, exit: TaskBodyExit) {
        task_finish_slot_with_body(Some(self.id), Some(self.slot), None, exit, |_, _| {});
    }
}

#[cfg(test)]
#[test]
fn ordinary_linked_body_failure_waits_for_child_and_observes_exact_alias() {
    use crate::host::BufferHost;

    // Prove the real publication primitive independently of worker timing.
    let (parent, parent_cancel) = create_task_state(None, None, 701);
    let (child, child_cancel) = create_task_state(None, Some(parent), 701);
    let parent_body = Producer::pin(parent, 701, &parent_cancel);
    let child_body = Producer::pin(child, 701, &child_cancel);
    let parent_slot = task_slot(parent, 0, Span::default()).unwrap();
    let child_slot = task_slot(child, 0, Span::default()).unwrap();
    let value = task_object(parent);
    let alias = value.clone();
    let mut vm = Vm::new(BufferHost::new());
    let check = |vm: &mut Vm<BufferHost>, receiver: &Value, method: &str, expected: bool| {
        assert!(matches!(call_task_method(vm, method, receiver, 0, Span::default()),
            Ok(Value::Bool(actual)) if actual == expected), "{method}");
    };

    drop(parent_cancel);
    parent_body.finish(TaskBodyExit::WorkerFailed);
    check(&mut vm, &alias, "IsDone", false);
    check(&mut vm, &alias, "IsFailed", false);
    check(&mut vm, &value, "Cancel", true);
    check(&mut vm, &alias, "Cancel", false);
    check(&mut vm, &alias, "IsCancelled", true);
    assert!(child_slot.observe().is_cancelled());

    drop(child_cancel);
    child_body.finish(TaskBodyExit::Completed);
    assert!(child_slot.observe().is_cancelled());
    check(&mut vm, &alias, "IsDone", true);
    check(&mut vm, &value, "IsFailed", true);
    check(&mut vm, &alias, "IsCompleted", false);
    check(&mut vm, &alias, "IsCancelled", false);
    check(&mut vm, &value, "Cancel", false);

    // Clear only these exact already-terminal fixtures; never a sweep.
    let removed = {
        let mut table = task_table().lock().unwrap();
        assert!(table.get(&parent).is_some_and(|slot| Arc::ptr_eq(slot, &parent_slot)));
        assert!(table.get(&child).is_some_and(|slot| Arc::ptr_eq(slot, &child_slot)));
        (table.remove(&parent), table.remove(&child))
    };
    drop(removed);
}
