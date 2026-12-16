//! Opaque ordinary VM observer and direct producer, separate from Task IDs.
use super::*;
use crate::scheduler::ordinary_ownership::{BodyReceipt, Reservation, Route};
use crate::checker::CheckedProject;
use std::collections::BTreeSet;
use std::fmt;
use std::thread::{self, ThreadId};

pub(crate) struct Scope {
    scheduler: u64,
    root: ThreadId,
    project: std::sync::Weak<CheckedProject>,
    allowed_modules: Option<BTreeSet<String>>,
    #[cfg(test)]
    published: Mutex<Vec<TaskOutcome>>,
    #[cfg(test)]
    rollback_probe: Mutex<Option<std::sync::Weak<TaskSlot>>>,
    #[cfg(test)]
    rollback_before_terminal: AtomicBool,
}

impl Scope {
    pub(crate) fn root(
        scheduler: u64, project: &Arc<CheckedProject>, allowed: Option<&BTreeSet<String>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            scheduler, root: thread::current().id(),
            project: Arc::downgrade(project), allowed_modules: allowed.cloned(),
            #[cfg(test)]
            published: Mutex::new(Vec::new()),
            #[cfg(test)]
            rollback_probe: Mutex::new(None),
            #[cfg(test)]
            rollback_before_terminal: AtomicBool::new(false),
        })
    }

    pub(crate) fn is_root(&self, scheduler: u64) -> bool {
        scheduler == self.scheduler && thread::current().id() == self.root
    }

    pub(crate) fn owns_scheduler(&self, scheduler: u64) -> bool { scheduler == self.scheduler }

    pub(crate) fn matches_project(&self, project: &Arc<CheckedProject>) -> bool {
        self.project.as_ptr() == Arc::as_ptr(project)
    }

    pub(crate) fn allowed_modules(&self) -> Option<&BTreeSet<String>> {
        self.allowed_modules.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn completed_outcomes(&self) -> Vec<TaskOutcome> {
        self.published.lock().expect("managed test outcomes").clone()
    }
}

#[derive(Clone)]
pub struct Observer {
    slot: Arc<TaskSlot>,
    scope: Arc<Scope>,
}

impl fmt::Debug for Observer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("Task(<managed>)") }
}

impl Observer {
    pub(crate) fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }

    pub(crate) fn in_scope(&self, scope: &Arc<Scope>) -> bool {
        Arc::ptr_eq(scope, &self.scope)
    }

    pub(super) fn method<H: Host>(
        &self, vm: &mut Vm<H>, name: &str, module: usize, span: Span,
    ) -> R<Value> {
        if !vm.managed_task_access(&self.scope, name == "Join") {
            return Err(err(module, span, "the managed Task does not belong to this checked use")
                .with_code("E_TASK_CARRIER_UNPROVEN"));
        }
        match name {
            "Join" => return task_join_slot(vm, &self.slot, module, span).map(Value::Bool),
            "Cancel" => return Ok(Value::Bool(task_cancel_slot(&self.slot))),
            _ => {}
        }
        let state = self.slot.state.lock().expect("managed Task state");
        Ok(Value::Bool(match name {
            "IsDone" => state.terminal.is_some(),
            "IsCompleted" => state.terminal == Some(TaskOutcome::Completed),
            "IsFailed" => state.terminal == Some(TaskOutcome::Failed),
            "IsCancelled" => match state.terminal {
                Some(outcome) => outcome == TaskOutcome::Cancelled,
                None => state.active_cancel.as_ref().is_some_and(|cancel| cancel.is_cancelled()),
            },
            _ => return Err(err(module, span, "unsupported managed Task method")
                .with_code("E_TASK_CARRIER_UNPROVEN")),
        }))
    }

    #[cfg(test)]
    pub(crate) fn weak(&self) -> std::sync::Weak<TaskSlot> { Arc::downgrade(&self.slot) }
}

pub(crate) struct Producer {
    slot: Arc<TaskSlot>,
    pub(crate) trace: i64,
    pub(crate) cancel: Arc<TaskCancellation>,
    #[cfg(test)]
    scope: Arc<Scope>,
}

impl Producer {
    pub(crate) fn admit(
        scope: Arc<Scope>, scheduler: u64, reservation: Reservation,
    ) -> Option<(Self, Observer, BodyReceipt)> {
        if !scope.is_root(scheduler) {
            return None;
        }
        // This number names the ledger row only. It is never published as a
        // Value, inserted into any Task table, or used to select a slot.
        let trace = next_task_id();
        let close = reservation.close_signal();
        let (body, terminal) = reservation.bind(trace, None, Route::Ordinary);
        let (slot, cancel) = task_slot_parts(None, None, scheduler, Some(terminal), Some(close), false);
        #[cfg(test)]
        let test_scope = scope.clone();
        let observer = Observer { slot: slot.clone(), scope };
        Some((Self {
            slot, trace, cancel,
            #[cfg(test)]
            scope: test_scope,
        }, observer, body))
    }

    /// Caller retires the exact evaluated capture/worker VM first. The
    /// producer itself stays alive across dispatch and body-receipt cleanup.
    pub(crate) fn publish(&self, failed: bool) {
        task_finish_slot(None, Some(self.slot.clone()), None, |cancelled, state| {
            #[cfg(test)]
            if let Some(weak) = self.scope.rollback_probe.lock().expect("rollback probe").take() {
                self.scope.rollback_before_terminal.store(weak.upgrade().is_none(), Ordering::Release);
            }
            if failed && !cancelled {
                state.outcome = TaskOutcome::Failed;
            }
        });
        #[cfg(test)]
        if let Some(outcome) = self.slot.state.lock().expect("managed test terminal").terminal {
            self.scope.published.lock().expect("managed test outcomes").push(outcome);
        }
    }
}


#[test]
fn managed_queue_refusal_releases_transferred_observer_before_terminal() {
    use crate::scheduler::ordinary_ownership::Ledger;
    use crate::scheduler::{OwnedScheduler, SchedulerBinding};

    let program = crate::driver::build_sources("main.wang", &[("main.wang".into(), r#"
        fn plain() {}
        fn recipient(value: Task) { Assert(value.IsCompleted()); }
        fn main() {}
    "#.into())]).unwrap();
    let owned = SchedulerBinding::Owned(OwnedScheduler::new(1, Arc::new(FsGrants::default())));
    let queue = owned.queue().clone();
    let scope = Scope::root(queue.identity(), &program, None);
    let (ledger, entry) = Ledger::test_entry();
    let original = queue.submit_managed_task(
        scope.clone(), program.clone(), 0, "plain".into(), vec![], entry.reserve().unwrap(),
    ).unwrap();
    let SchedulerBinding::Owned(owner) = owned else { unreachable!() };
    assert_eq!(owner.finish(), Some((1, 0)));
    assert_eq!(scope.completed_outcomes(), [TaskOutcome::Completed]);

    let foreign = Scope::root(queue.identity(), &program, None); // Same numeric pool, wrong original scope.
    let impossible = queue.submit_managed_task(
        foreign.clone(), program.clone(), 0, "recipient".into(),
        vec![SendValue::ManagedTask(original.clone())], entry.reserve().unwrap(),
    );
    assert!(impossible.is_none() && foreign.completed_outcomes().is_empty());
    assert!(SendValue::from_value(&Value::ManagedTask(original.clone())).is_err());
    assert!(crate::value::Shared::from_value(&Value::ManagedTask(original.clone())).is_err());
    let weak = original.weak();
    *scope.rollback_probe.lock().unwrap() = Some(weak.clone());
    let rejected = queue.submit_managed_task(
        scope.clone(), program, 0, "recipient".into(),
        vec![SendValue::ManagedTask(original)], entry.reserve().unwrap(),
    ).unwrap();
    assert!(scope.rollback_before_terminal.load(Ordering::Acquire));
    assert!(weak.upgrade().is_none());
    assert_eq!(scope.completed_outcomes(), [TaskOutcome::Completed, TaskOutcome::Failed]);
    let rejected_weak = rejected.weak();
    drop(rejected);
    assert!(rejected_weak.upgrade().is_none());
    let (reserved, live, _) = ledger.snapshot();
    assert_eq!((reserved, live), (0, 0));
}
