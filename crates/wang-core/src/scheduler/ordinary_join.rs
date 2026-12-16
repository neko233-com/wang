//! Windows private ordinary-worker transfer. A parked waiter still owns its
//! original task, pending ticket and body receipt. No continuation slot, child
//! task, VM stack, worker thread, or profile stays alive for this wait.

use super::{ordinary_join_observation::JoinAttempt,
    ordinary_ownership::{Authority, BodyReceipt, FrameHandoffTail, JoinAdmission},
    FinishGuard, Scheduler, TaskFinishGuard, Work};
use crate::builtins::{self, OrdinaryJoinTarget, ResumeJoin, TaskCancellation, TaskOutcome};
use crate::checker::CheckedProject;
use crate::host::StdHost;
use crate::interp::{ordinary_join::{JoinCarry, OrdinaryJoinPlan}, SendValue, Vm};
use crate::value::Obj;
use std::sync::atomic::Ordering;
use std::sync::Arc;

// Deliberately independent of the existing explicit-frame quota. At the cap,
// fall back before moving arguments or completing any part of the invocation.
const LIMIT: usize = 64;

pub(super) struct JoinPermit(Arc<Scheduler>);

impl Drop for JoinPermit {
    fn drop(&mut self) {
        self.0.ordinary_joins.fetch_sub(1, Ordering::SeqCst);
    }
}

pub(super) struct Prepared {
    target: OrdinaryJoinTarget,
    plan: OrdinaryJoinPlan,
    output: SendValue,
    carry: JoinCarry,
    authority: Authority,
    permit: JoinPermit,
    observation: Option<Arc<JoinAttempt>>,
}

impl Prepared {
    pub(super) fn take(
        scheduler: &Arc<Scheduler>, program: &Arc<CheckedProject>,
        module: usize, name: &str, args: &mut Vec<SendValue>,
        plan: &mut Option<OrdinaryJoinPlan>, cancel: Option<&Arc<TaskCancellation>>,
        owner: &mut Option<Authority>,
    ) -> Option<Self> {
        let Some(checked) = plan.as_ref() else { return None };
        let Some(cancel) = cancel else { return None };
        if crate::profiler::otel_enabled()
            || !checked.matches_job(program, module, name)
        {
            return None;
        }
        let [SendValue::Handle { name, id }, SendValue::Handle { name: output, .. }, rest @ ..] = args.as_slice()
        else { return None };
        if name.as_str() != Obj::TASK_KEY || output.as_str() != Obj::CHANNEL_KEY {
            return None;
        }
        let carry = checked.capture(rest)?;
        let required_owner = match checked.admission {
            JoinAdmission::FreshMainOnly => {
                // No check should mint or consume a receipt before eligibility.
                if scheduler.parallelism() < 2 || scheduler.workers.load(Ordering::SeqCst) < 2 {
                    return None;
                }
                Some(owner.as_ref()?)
            }
            #[cfg(test)]
            JoinAdmission::ExistingFixture => None,
        };
        let Some(target) = builtins::pending_ordinary_join_target(
            *id, scheduler.identity(), cancel, required_owner,
        )
        else { return None };
        if scheduler.ordinary_joins.fetch_update(Ordering::SeqCst, Ordering::SeqCst,
            |active| (active < LIMIT).then_some(active + 1)).is_err()
        {
            return None;
        }
        let permit = JoinPermit(scheduler.clone());
        let observation = required_owner.and_then(Authority::fresh_join_observation);
        let output = args.remove(1); // exactly the checked channel parameter
        args.clear(); // the pinned target and fixed Bool, not the nominal task capture, survive
        let authority = owner.take().expect("owned ordinary Join");
        Some(Self { target, plan: plan.take().expect("checked split"), output, carry, authority, permit,
            observation })
    }

    pub(super) fn park(
        self, program: Arc<CheckedProject>, module: usize, name: String,
        task_id: Option<i64>, cancel: Option<Arc<TaskCancellation>>,
        task_guard: TaskFinishGuard, ticket: FinishGuard, body: BodyReceipt,
    ) -> Option<Arc<JoinAttempt>> {
        let Self { target, plan, output, carry, authority, permit, observation } = self;
        let id = task_id.expect("owned worker id");
        let cancel = cancel.expect("owned worker cancellation");
        let after_dispatch = observation.clone();
        builtins::register_ordinary_join(target, Box::new(OrdinaryJoinJob {
            plan, output, carry, permit, program, module, name, id, cancel, authority, observation,
            guards: Guards { task_guard: task_guard, ticket, body },
        }));
        after_dispatch
    }
}

struct Guards {
    // Declaration order is the real ordinary epilogue: invoke existing
    // terminal/parent publication before pending release, then retire body.
    task_guard: TaskFinishGuard,
    ticket: FinishGuard,
    body: BodyReceipt,
}

pub(crate) struct OrdinaryJoinJob {
    plan: OrdinaryJoinPlan,
    output: SendValue,
    carry: JoinCarry,
    permit: JoinPermit,
    program: Arc<CheckedProject>,
    module: usize,
    name: String,
    id: i64,
    cancel: Arc<TaskCancellation>,
    authority: Authority,
    observation: Option<Arc<JoinAttempt>>,
    guards: Guards,
}

impl OrdinaryJoinJob {
    pub(crate) fn registration_identity(&self) -> (i64, Arc<TaskCancellation>) {
        (self.id, Arc::clone(&self.cancel))
    }

    pub(crate) fn observation(&self) -> Option<&Arc<JoinAttempt>> {
        self.observation.as_ref()
    }

    pub(crate) fn registration_tail(&self) -> FrameHandoffTail {
        self.guards.body.park_join(self.observation.clone())
    }

    pub(crate) fn handoff_tail(&self) -> FrameHandoffTail {
        self.guards.body.acquire_join_handoff()
    }

    pub(crate) fn ready(self: Box<Self>, value: ResumeJoin) {
        self.guards.body.ready_join();
        let scheduler = self.guards.ticket.0.clone();
        scheduler.enqueue(Work::OrdinaryJoin(self, value));
    }

    pub(crate) fn discard(self: Box<Self>, dispatch_failed: bool) {
        let Self { plan, output, carry: _, permit, program, module: _, name, id: _,
            cancel, authority, observation, mut guards } = *self;
        drop((plan, output, permit, program, name, cancel, authority, observation));
        if dispatch_failed {
            guards.task_guard.mark_refused();
        }
        drop(guards);
    }

    pub(super) fn execute(self: Box<Self>, delivered: ResumeJoin) {
        let Self { plan, output, carry, permit, program, module, name, id,
            cancel, authority, observation, mut guards } = *self;
        guards.body.run_join_suffix();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if cancel.is_cancelled() {
                return false; // caller cancellation is checked even for ready delivery
            }
            let qualified = matches!(delivered, ResumeJoin::Terminal(TaskOutcome::Completed));
            match Vm::<StdHost>::run_ordinary_join_suffix(
                &program, guards.ticket.0.clone(), authority, id,
                cancel.clone(), &plan, module, &name, output, carry, qualified,
            ) {
                Ok(()) => {
                    if qualified {
                        if let Some(observation) = &observation {
                            observation.suffix_succeeded();
                        }
                    }
                    false
                }
                Err(diagnostic) => {
                    if !cancel.is_cancelled() && diagnostic.code.as_deref() != Some("E_TASK_PANIC") {
                        eprintln!("[wang] coroutine `{name}` failed: {}", diagnostic.message);
                    }
                    true
                }
            }
        }));
        match result {
            Ok(false) => {}
            Ok(true) => guards.task_guard.mark_failed(),
            Err(_) => {
                guards.task_guard.mark_failed();
                eprintln!("[wang] a coroutine panicked");
            }
        }
        drop((permit, program, name, cancel));
        drop(guards);
    }
}
