//! Closed Task slots retain observations, not an active cancellation graph.
use super::*;

#[derive(Default)]
struct Slots(Vec<i64>);

impl Slots {
    fn new_task(
        &mut self, token: Option<Arc<AtomicBool>>, parent: Option<i64>,
    ) -> (i64, Arc<TaskCancellation>) {
        let (id, cancel) = create_task_state(token, parent, 0);
        self.0.push(id);
        (id, cancel)
    }
}

impl Drop for Slots {
    fn drop(&mut self) {
        let removed: Vec<_> = {
            let mut table = task_table().lock().unwrap();
            self.0.drain(..).filter_map(|id| table.remove(&id)).collect()
        };
        drop(removed);
    }
}

#[test]
fn terminal_slots_release_the_active_graph_after_the_last_producer_pin() {
    let mut tasks = Slots::default();
    let token = Arc::new(AtomicBool::new(false));
    let token_probe = Arc::downgrade(&token);
    let (root, root_flag) = tasks.new_task(Some(token), None);
    let root_probe = Arc::downgrade(&root_flag);
    drop(root_flag);
    let (child, child_pin) = tasks.new_task(None, Some(root));
    let child_probe = Arc::downgrade(&child_pin);
    let root_observer = observed_task_record(root).unwrap();
    let child_observer = observed_task_record(child).unwrap();

    task_finish(root);
    assert!(!task_is_done(root)); // one child still holds the logical barrier
    assert!(root_observer.active_cancellation().is_some());
    task_finish(child);
    assert!(task_is_done(root) && task_is_done(child));
    assert!(root_observer.active_cancellation().is_none());
    assert!(child_observer.active_cancellation().is_none());
    // A genuine producer pin may outlive publication. The historical
    // slots/aliases retained above must not keep its data alive afterward.
    assert!(root_probe.upgrade().is_some());
    assert!(token_probe.upgrade().is_some());
    drop(child_pin);
    assert!(child_probe.upgrade().is_none());
    assert!(root_probe.upgrade().is_none());
    assert!(token_probe.upgrade().is_none());

    for (id, old) in [(root, root_observer), (child, child_observer)] {
        assert!(Arc::ptr_eq(&old, &observed_task_record(id).unwrap()));
        assert_eq!(old.state.lock().unwrap().terminal, Some(TaskOutcome::Completed));
        assert!(!task_cancel(id));
        assert!(!task_is_cancelled(id) && !task_is_failed(id));
    }
}

#[test]
fn live_parent_cancellation_and_failure_aggregate_but_terminal_parents_do_not_relink() {
    let mut tasks = Slots::default();
    for expected in [TaskOutcome::Cancelled, TaskOutcome::Failed] {
        let (root, _) = tasks.new_task(None, None);
        let (child, child_flag) = tasks.new_task(None, Some(root));
        task_finish(root);
        assert!(task_cancel(root));
        assert!(child_flag.is_cancelled());
        assert!(task_is_cancelled(child));
        if expected == TaskOutcome::Failed {
            task_mark_failed(child);
        }
        task_finish(child);
        for id in [root, child] {
            let slot = observed_task_record(id).unwrap();
            let state = slot.state.lock().unwrap();
            assert_eq!(state.terminal, Some(expected));
            assert_eq!(state.children, 0);
            assert!(state.parent.is_none() && state.active_cancel.is_none());
            drop(state);
            assert!(!task_cancel(id));
            assert_eq!(task_is_failed(id), expected == TaskOutcome::Failed);
            assert_eq!(task_is_cancelled(id), expected == TaskOutcome::Cancelled);
            assert!(link_task_parent(Some(id)).is_none());
            assert_eq!(probe_scope(id), (0, true, true));
        }
    }
}

#[test]
fn releasing_a_late_deep_producer_pin_collects_the_retired_chain() {
    let mut tasks = Slots::default();
    let (root, mut producer) = tasks.new_task(None, None);
    let ancestor = Arc::downgrade(&producer);
    let mut tail = root;
    for _ in 0..1024 {
        let (next, pin) = tasks.new_task(None, Some(tail));
        task_finish(tail);
        tail = next;
        producer = pin;
    }
    assert!(!task_is_done(root));
    task_finish(tail);
    assert!(task_is_done(root) && task_is_done(tail));
    assert!(ancestor.upgrade().is_some());
    assert_eq!(Arc::strong_count(&producer), 1);
    drop(producer);
    assert!(ancestor.upgrade().is_none());
    assert!(observed_task_record(root).is_some());
}
