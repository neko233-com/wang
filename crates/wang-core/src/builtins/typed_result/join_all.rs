//! One root, two original producer-only watchers, no worker authority.
use super::{RetiredTerminal, RootThread, TaskValue, TypedPacket, WorkerExit};
use std::sync::{Arc, Condvar, Mutex, Weak, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(super) enum Notice { Value, Hard(&'static str) }

impl Notice {
    pub(super) fn of(packet: &TypedPacket) -> Self {
        match packet {
            Ok(RetiredTerminal::Value(TaskValue::I32(_))) => Self::Value,
            Ok(RetiredTerminal::Rejected(_) | RetiredTerminal::Cancelled(WorkerExit::HardFailure)) =>
                Self::Hard("E_TYPED_TASK_FAILED"),
            Ok(RetiredTerminal::Cancelled(_)) => Self::Hard("E_TYPED_TASK_CANCELLED"),
            Ok(_) => Self::Hard("E_TYPED_TASK_STATE"),
            Err(code) => Self::Hard(*code),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Failure {
    pub(crate) ordinal: Option<usize>,
    pub(crate) code: &'static str,
}

impl Failure {
    fn root(code: &'static str) -> Self { Self { ordinal: None, code } }
}

#[derive(Default)]
struct State {
    registered: usize,
    scope: Option<Weak<AtomicBool>>,
    posted: [bool; 2],
    first_hard: Option<Failure>,
    decided: bool,
}

pub(crate) struct Hub {
    owner: RootThread,
    scheduler: u64,
    state: Mutex<State>,
    ready: Condvar,
}

pub(crate) struct Watch {
    hub: Arc<Hub>,
    ordinal: usize,
}

impl Hub {
    pub(crate) fn new(owner: RootThread, scheduler: u64) -> Self {
        Self { owner, scheduler, state: Mutex::new(State::default()), ready: Condvar::new() }
    }

    // Called before the reservation binds/enqueues. This linear token only
    // rides in the resulting original RetirementProducer; it cannot offer work.
    pub(crate) fn register(
        self: &Arc<Self>, ordinal: usize, owner: RootThread, scheduler: u64, scope: Weak<AtomicBool>,
    ) -> Option<Watch> {
        if !self.owner.is_current() || !owner.is_current() || scheduler != self.scheduler
            || !scope.upgrade().is_some_and(|closed| !closed.load(Ordering::SeqCst))
        { return None; }
        let mut state = self.state.lock().ok()?;
        if state.decided || ordinal >= state.posted.len() || ordinal != state.registered
            || state.scope.as_ref().is_some_and(|old| !Weak::ptr_eq(old, &scope))
        { return None; }
        if state.scope.is_none() { state.scope = Some(scope); }
        state.registered += 1;
        Some(Watch { hub: self.clone(), ordinal })
    }

    pub(crate) fn wait(&self, scheduler: u64, budget: Duration) -> Result<(), Failure> {
        let owner = || Failure::root("E_TYPED_TASK_OWNER");
        let broken = || Failure::root("E_TYPED_TASK_STATE");
        if !self.owner.is_current() || scheduler != self.scheduler { return Err(owner()); }
        let mut state = self.state.lock().map_err(|_| broken())?;
        if state.registered != 2 || state.decided { return Err(broken()); }
        let start = Instant::now();
        loop {
            let outcome = if !state.scope.as_ref().and_then(Weak::upgrade)
                .is_some_and(|closed| !closed.load(Ordering::SeqCst))
            {
                Some(Err(owner()))
            } else if let Some(first) = state.first_hard {
                Some(Err(first))
            } else if state.posted == [true; 2] {
                Some(Ok(()))
            } else { None };
            if let Some(outcome) = outcome {
                state.decided = true;
                return outcome;
            }
            let left = budget.saturating_sub(start.elapsed());
            if left.is_zero() {
                // A locked decision wins over a later publication. Never
                // issue cancellation here: the original root owns close/drain.
                state.decided = true;
                return Err(Failure::root("E_TYPED_TASK_TIMEOUT"));
            }
            state = self.ready.wait_timeout(state, left).map_err(|_| broken())?.0;
        }
    }
}

impl Watch {
    pub(super) fn publish(self, notice: Notice) {
        if let Ok(mut state) = self.hub.state.lock() {
            if !state.decided {
                state.posted[self.ordinal] = true;
                if let Notice::Hard(code) = notice {
                    // The mutex acquisition orders complete retirement
                    // notices, not worker-body failure timestamps.
                    state.first_hard.get_or_insert(Failure { ordinal: Some(self.ordinal), code });
                }
            }
        }
        self.hub.ready.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtins::{task_finish, task_mark_failed, task_record};
    use crate::scheduler::ordinary_ownership::Ledger;

    #[test]
    fn peer_hard_wins_while_earlier_original_body_is_held() {
        let root = RootThread::capture().unwrap();
        for left_ready_before_join in [false, true] {
            let (ledger, entry) = Ledger::test_entry();
            let hub = Arc::new(Hub::new(root, 41));
            let one = entry.reserve().unwrap();
            let another = entry.reserve().unwrap();
            let watch_a = hub.register(0, root, 41, one.close_signal()).unwrap();
            let (foreign_ledger, foreign) = Ledger::test_entry();
            let wrong = foreign.reserve().unwrap();
            assert!(hub.register(1, root, 41, wrong.close_signal()).is_none());
            drop(wrong);
            assert_eq!(foreign_ledger.snapshot().0, 0);
            let watch_b = hub.register(1, root, 41, another.close_signal()).unwrap();
            assert!(hub.register(1, root, 41, another.close_signal()).is_none());
            let (a, _, body_a, mut observer_a) = super::super::reserve(root, 41, one).unwrap();
            let (b, _, body_b, mut observer_b) = super::super::reserve(root, 41, another).unwrap();
            let producer_a = observer_a.prepare_retirement_with_group(Some(watch_a));
            let producer_b = observer_b.prepare_retirement_with_group(Some(watch_b));
            body_a.reject_offer(); // Private proof control, not a real dispatch.
            body_b.reject_offer();
            task_mark_failed(a);
            task_finish(a); // Terminal flag alone is not a retirement notice.
            task_mark_failed(b);
            task_finish(b);
            assert!(task_record(a).is_none() && task_record(b).is_none());
            assert_eq!(ledger.snapshot().1, 2);
            drop(body_b);
            producer_b.after_worker_retired(None, WorkerExit::HardFailure);

            let held = if left_ready_before_join {
                drop(body_a);
                producer_a.after_worker_retired(None, WorkerExit::HardFailure);
                None
            } else { Some((body_a, producer_a)) };
            assert_eq!(ledger.snapshot().1, usize::from(held.is_some()));
            assert_eq!(hub.wait(41, Duration::ZERO),
                Err(Failure { ordinal: Some(1), code: "E_TYPED_TASK_FAILED" }));
            if let Some((body_a, producer_a)) = held {
                drop(body_a);
                producer_a.after_worker_retired(None, WorkerExit::HardFailure);
            }
            assert_eq!(ledger.snapshot().1, 0);
            assert_eq!(hub.wait(41, Duration::ZERO), Err(Failure::root("E_TYPED_TASK_STATE")));
        }
    }
}
