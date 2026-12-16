//! Checked ordinary Task work on the existing VM worker pool.
use super::{ordinary_ownership::{BodyReceipt, QueueObservation, Reservation}, FinishGuard,
    Scheduler, Work};
use crate::builtins::managed_task::{Observer, Producer, Scope};
use crate::checker::CheckedProject;
use crate::host::StdHost;
use crate::interp::{SendValue, Vm};
use std::sync::{Arc, atomic::Ordering};

pub(super) struct Job {
    scope: Arc<Scope>,
    project: Arc<CheckedProject>,
    pub(super) producer: Producer,
    module: usize,
    name: String,
    args: Vec<SendValue>,
    body: BodyReceipt,
    pending: FinishGuard,
}

impl Scheduler {
    pub(crate) fn submit_managed_task(
        self: &Arc<Self>, scope: Arc<Scope>, project: Arc<CheckedProject>, module: usize,
        name: String, args: Vec<SendValue>, reservation: Reservation,
    ) -> Option<Observer> {
        if !scope.matches_project(&project) || args.iter().any(|value| {
            matches!(value, SendValue::ManagedTask(alias) if !alias.in_scope(&scope))
        }) {
            return None; // Drop evaluated owners and unbound reservation.
        }
        let (producer, observer, body) = Producer::admit(scope.clone(), self.identity(), reservation)?;
        self.state.pending.fetch_add(1, Ordering::SeqCst);
        self.enqueue(Work::Managed(Box::new(Job {
            scope, project, producer, module, name, args, body,
            pending: FinishGuard(self.clone(), false),
        })));
        Some(observer)
    }
}

impl Job {
    pub(super) fn observe_queue(&self) -> QueueObservation { self.body.observe_queue() }

    pub(super) fn reject(self) {
        let Self { scope, project, producer, module: _, name, args, body, pending } = self;
        body.reject_offer();
        drop((args, scope, project, name));
        producer.publish(true);
        drop(pending);
        drop(body);
        drop(producer);
    }

    pub(super) fn execute(self) {
        let Self { scope, project, producer, module, name, args, body, pending } = self;
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let owner = body.start();
            if !scope.owns_scheduler(pending.0.identity()) ||
                !owner.owns_worker_scope_signal(producer.trace, &producer.cancel)
            {
                return true;
            }
            if producer.cancel.is_cancelled() {
                return false;
            }
            let mut vm = Vm::<StdHost>::new(StdHost::new());
            vm.attach_scheduler(pending.0.clone());
            vm.mark_worker();
            // Internal trace only, needed by the existing ledger for
            // channel delivery. No managed Task lookup uses this key.
            vm.enter_task(Some(producer.trace), producer.cancel.clone());
            vm.enter_ordinary_worker(owner);
            vm.set_allowed_modules(scope.allowed_modules());
            vm.enter_managed_task_worker(scope);
            if vm.load(project, false).is_err() {
                return true;
            }
            vm.run_function(module, &name, args.into_iter().map(SendValue::into_value).collect()).is_err()
        })).unwrap_or(true);
        drop(name);
        producer.publish(failed);
        drop(pending);
        drop(body);
        drop(producer);
    }
}
