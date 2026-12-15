use super::*;

#[derive(Default)]
struct Tasks(Vec<i64>);

impl Tasks {
    fn new_task(&mut self, parent: Option<i64>) -> i64 {
        let (id, _) = create_task_state(None, parent, 0);
        self.0.push(id);
        id
    }
}

impl Drop for Tasks {
    fn drop(&mut self) {
        let mut table = task_table().lock().unwrap();
        for id in self.0.drain(..) {
            table.remove(&id);
        }
    }
}

#[test]
fn typed_value_waits_for_the_last_child_and_cannot_be_overwritten() {
    let mut tasks = Tasks::default();
    let parent = tasks.new_task(None);
    let child_a = tasks.new_task(Some(parent));
    let child_b = tasks.new_task(Some(parent));
    task_finish_value(parent, TaskValue::I32(i32::MIN));
    assert!(!task_is_done(parent));
    assert_eq!(observed_task_value(parent), None);
    task_finish_value(parent, TaskValue::I32(7));
    task_finish(child_a);
    assert!(!task_is_done(parent));
    assert_eq!(observed_task_value(parent), None);
    task_finish_value(child_b, TaskValue::I32(i32::MAX));
    assert!(task_is_done(parent));
    assert_eq!(observed_task_value(parent), Some(TaskValue::I32(i32::MIN)));
    assert_eq!(observed_task_value(child_b), Some(TaskValue::I32(i32::MAX)));
    task_finish_value(parent, TaskValue::I32(99));
    assert_eq!(observed_task_value(parent), Some(TaskValue::I32(i32::MIN)));
}

#[test]
fn typed_candidate_is_discarded_on_parent_cancel_or_child_failure() {
    let mut tasks = Tasks::default();
    let cancelled = tasks.new_task(None);
    let child_c = tasks.new_task(Some(cancelled));
    task_finish_value(cancelled, TaskValue::I32(10));
    assert!(task_cancel(cancelled));
    assert!(!task_is_done(cancelled));
    task_finish(child_c);
    assert!(task_is_done(cancelled) && task_is_cancelled(cancelled));
    assert_eq!(observed_task_value(cancelled), None);
    assert_eq!(task_record(cancelled).unwrap().state.lock().unwrap().return_value, None);

    let failed = tasks.new_task(None);
    let child_f = tasks.new_task(Some(failed));
    task_finish_value(failed, TaskValue::I32(20));
    task_mark_failed(child_f);
    task_finish_value(child_f, TaskValue::I32(21));
    assert!(task_is_done(failed) && task_is_failed(failed));
    assert_eq!(observed_task_value(failed), None);
    assert_eq!(observed_task_value(child_f), None);
    assert_eq!(task_record(failed).unwrap().state.lock().unwrap().return_value, None);
}

#[test]
fn a_status_only_completion_cannot_acquire_a_value_retroactively() {
    let mut tasks = Tasks::default();
    let parent = tasks.new_task(None);
    let child = tasks.new_task(Some(parent));
    task_finish(parent);
    task_finish_value(parent, TaskValue::I32(1));
    task_finish(child);
    assert!(task_is_done(parent));
    assert!(!task_is_cancelled(parent) && !task_is_failed(parent));
    assert_eq!(observed_task_value(parent), None);
}
