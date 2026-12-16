//! Move a real ordinary body's existing obligations across the checked receive.

use super::{ordinary_ownership::{Authority, BodyReceipt}, FinishGuard, Scheduler, TaskFinishGuard, Work};
use crate::builtins::{ordinary_receive::{Check, Offer}, TaskCancellation};
use crate::checker::CheckedProject;
use crate::host::StdHost;
use crate::interp::{ordinary_receive::{Delivery, OrdinaryReceivePlan}, SendValue, Vm};
use std::sync::Arc;

pub(super) struct Prepared {
    offer: Offer,
    plan: OrdinaryReceivePlan,
    output: SendValue,
    owner: Authority,
    id: i64,
}

impl Prepared {
    pub(super) fn take(
        scheduler: &Arc<Scheduler>, project: &Arc<CheckedProject>, module: usize, name: &str,
        args: &mut Vec<SendValue>, plan: OrdinaryReceivePlan, id: i64,
        cancel: &Arc<TaskCancellation>, owner: &mut Option<Authority>,
    ) -> Option<Self> {
        if crate::profiler::otel_enabled() || cancel.is_cancelled() || !plan.matches_job(project, module, name) {
            return None;
        }
        let [input, output] = args.as_slice() else { return None };
        let offer = Offer::reserve(input, output, id, scheduler.identity(), cancel)?;
        // A refused offer has not consumed captures or worker authority.
        let output = args.pop().expect("checked relay output");
        args.clear();
        Some(Self { offer, plan, output, owner: owner.take().expect("real worker authority"), id })
    }

    pub(super) fn park(
        self, project: Arc<CheckedProject>, module: usize, name: String,
        cancel: Arc<TaskCancellation>, task: TaskFinishGuard, ticket: FinishGuard, body: BodyReceipt,
    ) {
        let Self { offer, plan, output, owner, id } = self;
        let lease = body.receive_lease();
        let scheduler = ticket.0.clone();
        offer.install(lease, scheduler, Frame {
            plan, output, project, module, name, cancel, owner, id,
            guards: Guards { task: task, ticket, _body: body },
        });
    }
}

pub(crate) struct Frame {
    plan: OrdinaryReceivePlan,
    output: SendValue,
    project: Arc<CheckedProject>,
    module: usize,
    name: String,
    cancel: Arc<TaskCancellation>,
    owner: Authority,
    id: i64,
    guards: Guards,
}

struct Guards {
    // Terminal/parent publication, pending, body: the existing ordinary order.
    task: TaskFinishGuard,
    ticket: FinishGuard,
    _body: BodyReceipt,
}

impl Frame {
    pub(crate) fn finish(self, delivery: Option<Delivery>, failed_dispatch: bool) {
        let Self { plan, output, project, module, name, cancel, owner, id, mut guards } = self;
        if let Some(delivery) = delivery {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if cancel.is_cancelled() {
                    return false;
                }
                if let Err(diagnostic) = Vm::<StdHost>::run_ordinary_receive_suffix(
                    &project, guards.ticket.0.clone(), owner, id, cancel.clone(), &plan,
                    module, &name, output, delivery,
                ) {
                    if !cancel.is_cancelled() {
                        eprintln!("[wang] coroutine `{name}` failed: {}", diagnostic.message);
                    }
                    true
                } else {
                    false
                }
            }));
            match result {
                Ok(false) => {}
                Ok(true) => guards.task.mark_failed(),
                Err(_) => {
                    guards.task.mark_failed();
                    eprintln!("[wang] a coroutine panicked");
                }
            }
        } else {
            drop((output, owner));
            if failed_dispatch {
                guards.task.mark_refused();
            }
        }
        drop((plan, project, name, cancel));
        drop(guards);
    }
}

impl Scheduler {
    pub(crate) fn enqueue_ordinary_receive(&self, check: Check) {
        self.enqueue(Work::OrdinaryReceive(check));
    }
}
