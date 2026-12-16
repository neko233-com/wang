//! VM continuation for the one checked i32 deadline worker shape.
//! Only a sealed fresh source root can now grant it; no ordinary Task slot can.

use super::{FinishGuard, Scheduler, Work};
use crate::{
    builtins::typed_result::RootThread,
    ir::{task_delay_ms, DeadlineFailure},
    timer_queue::{
        owned::{OwnedTimer, ReactorRetireError, ReactorRetirement, TimerAdmission},
        DeadlineTicket,
    },
};
use std::{
    sync::{Arc, Mutex},
    thread::{self, ThreadId},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Terminal {
    Completed(i32),
    Failed(DeadlineFailure),
    Cancelled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    New,
    Queued,
    Armed,
    Ready,
    Terminal(Terminal),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TimerDebt {
    None,
    Offered,
    Retired(ThreadId),
}

struct State {
    phase: Phase,
    cancelled: bool,
    timer: TimerDebt,
}

type Shared = Arc<Mutex<State>>;

/// A checked root must retain this non-clone owner across timeout. Neither
/// the queue nor the one-shot producer ever owns the exact reactor handle.
pub(crate) struct Owner {
    root: RootThread,
    scheduler: u64,
    state: Shared,
    timer: OwnedTimer<Ticket>,
    admission: TimerAdmission<Ticket>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Cancel {
    Requested,
    AlreadyTerminal,
    WakeUnavailable,
    WrongOwner,
}

impl Owner {
    pub(crate) fn new(root: RootThread, scheduler: &Arc<Scheduler>) -> Option<Self> {
        if !root.is_current() {
            return None;
        }
        let (timer, admission) = OwnedTimer::new();
        Some(Self {
            root,
            scheduler: scheduler.identity(),
            state: Arc::new(Mutex::new(State {
                phase: Phase::New,
                cancelled: false,
                timer: TimerDebt::None,
            })),
            timer,
            admission,
        })
    }

    pub(super) fn submit(&self, scheduler: &Arc<Scheduler>, capture: i32, delay_ms: i64) -> bool {
        self.submit_frame(scheduler, capture, delay_ms, None)
    }

    pub(crate) fn submit_checked(
        &self, scheduler: &Arc<Scheduler>, capture: i32,
        reservation: super::ordinary_ownership::Reservation,
    ) -> Option<(crate::builtins::typed_result::Observer, bool)> {
        if !self.root.is_current() || self.scheduler != scheduler.identity()
            || self.state.lock().ok()?.phase != Phase::New
        {
            return None;
        }
        let (id, cancel, body, observer) = crate::builtins::typed_result::reserve(
            self.root, self.scheduler, reservation,
        )?;
        drop(cancel); // The slot retains its own shielded cancellation pin.
        let accepted = self.submit_frame(scheduler, capture, i64::from(capture), Some(Producer { id, body }));
        Some((observer, accepted))
    }

    #[cfg(test)]
    pub(crate) fn probe_after_arm(&self, scheduler: &Arc<Scheduler>, budget: Duration) -> bool {
        if !self.root.is_current() || self.scheduler != scheduler.identity() {
            return false;
        }
        let state = self.state.clone();
        let (send, receive) = std::sync::mpsc::channel();
        if !scheduler.try_enqueue(Work::Probe(Box::new(move || {
            if let Ok(state) = state.lock() {
                let _ = send.send((state.phase == Phase::Armed, 6 * 7));
            }
        }))) {
            return false;
        }
        receive.recv_timeout(budget).ok() == Some((true, 42))
    }

    #[cfg(test)]
    pub(crate) fn probe_fixture_retirement(&self) -> crate::timer_queue::RetirementProbe {
        self.timer.probe_retirement()
    }

    #[cfg(test)]
    pub(crate) fn original_thread_fixture(&self) -> Option<ThreadId> {
        self.timer.original_thread_fixture()
    }

    fn submit_frame(
        &self, scheduler: &Arc<Scheduler>, capture: i32, delay_ms: i64,
        producer: Option<Producer>,
    ) -> bool {
        if !self.root.is_current() || self.scheduler != scheduler.identity() {
            return false;
        }
        {
            let mut state = self.state.lock().expect("typed deadline state");
            if state.phase != Phase::New {
                return false;
            }
            state.phase = Phase::Queued;
        }
        scheduler.state.pending.fetch_add(1, super::Ordering::SeqCst);
        scheduler.try_enqueue(Work::TypedDeadline(Box::new(Turn {
            frame: Frame {
                capture,
                state: self.state.clone(),
                guard: FinishGuard(scheduler.clone(), false),
                producer,
            },
            stage: Stage::Start { delay_ms, admission: self.admission.clone() },
        })))
    }

    pub(crate) fn try_cancel_checked(&self) -> Result<bool, ReactorRetireError> {
        if !self.root.is_current() { return Err(ReactorRetireError::State); }
        let notify = {
            let mut state = match self.state.try_lock() {
                Ok(state) => state,
                Err(std::sync::TryLockError::WouldBlock) => return Ok(false),
                Err(std::sync::TryLockError::Poisoned(_)) => return Err(ReactorRetireError::Poisoned),
            };
            if matches!(state.phase, Phase::New | Phase::Terminal(_)) { return Ok(true); }
            state.cancelled = true;
            state.phase == Phase::Armed
        };
        if notify { self.admission.try_cancellation_changed() } else { Ok(true) }
    }

    pub(crate) fn cancel(&self) -> Cancel {
        if !self.root.is_current() {
            return Cancel::WrongOwner;
        }
        let notify = {
            let mut state = self.state.lock().expect("typed deadline state");
            if matches!(state.phase, Phase::Terminal(_)) {
                return Cancel::AlreadyTerminal;
            }
            state.cancelled = true;
            state.phase == Phase::Armed
        };
        // The timer's scan takes timer gate -> task state. Never request
        // its rearm while holding task state, including before registration.
        if notify && !self.admission.cancellation_changed() {
            return Cancel::WakeUnavailable;
        }
        Cancel::Requested
    }

    pub(super) fn terminal(&self) -> Option<Terminal> {
        if !self.root.is_current() {
            return None;
        }
        match self.state.lock().ok()?.phase {
            Phase::Terminal(outcome) => Some(outcome),
            _ => None,
        }
    }

    /// This proves timer retirement only, never scheduler worker retirement.
    /// Check the separate post-active-decrement receipt, then join the exact
    /// original OS reactor under the caller's bounded close budget.
    pub(crate) fn retire_timer_until(
        &mut self,
        until: Instant,
    ) -> Result<ReactorRetirement, ReactorRetireError> {
        if !self.root.is_current() {
            return Err(ReactorRetireError::State);
        }
        let debt = {
            // No potentially unbounded acquisition on the closing path.
            let state = self.state.try_lock().map_err(|err| match err {
                std::sync::TryLockError::Poisoned(_) => ReactorRetireError::Poisoned,
                std::sync::TryLockError::WouldBlock => ReactorRetireError::Active,
            })?;
            (matches!(state.phase, Phase::New | Phase::Terminal(_)) && state.timer != TimerDebt::Offered)
                .then_some(state.timer)
        };
        let Some(debt) = debt else {
            // Failed timer delivery can make terminal/receipt unreachable.
            // Do not mistake the still-outstanding ledger for a live OS
            // worker, or use abnormal inspection to retire a healthy one.
            return self.timer.observe_failed_exit();
        };
        let physical = self.timer.retire_idle_until(until)?;
        match (debt, physical) {
            (TimerDebt::None, ReactorRetirement::NeverStarted) => Ok(physical),
            (TimerDebt::Retired(expected), ReactorRetirement::Joined(actual))
                if expected == actual => Ok(physical),
            _ => Err(ReactorRetireError::State),
        }
    }
}


pub(crate) struct DeadlineWorker {
    pool: super::OwnedScheduler,
    root: RootThread,
    sealed: bool,
    thread: Option<std::thread::JoinHandle<()>>,
    settled: Option<Result<Option<ThreadId>, ReactorRetireError>>,
}

impl DeadlineWorker {
    pub(crate) fn new(pool: super::OwnedScheduler, root: RootThread) -> Self {
        Self { pool, root, sealed: false, thread: None, settled: None }
    }

    #[cfg(test)]
    pub(crate) fn original_thread_fixture(&self) -> Option<ThreadId> {
        if self.sealed {
            return self.thread.as_ref().map(|original| original.thread().id());
        }
        let pool = self.pool.0.pool.try_lock().ok()?;
        if let [original] = pool.threads.as_slice() { Some(original.thread().id()) } else { None }
    }

    /// Nonblocking stage: hold the unique original handle on pending,
    /// unknown status or timeout; only a signalled OS thread may be joined.
    pub(crate) fn try_retire(&mut self) -> Result<Option<ThreadId>, ReactorRetireError> {
        if !self.root.is_current() {
            return Err(ReactorRetireError::State);
        }
        if let Some(settled) = self.settled {
            return settled;
        }
        if !self.sealed {
            let scheduler = &self.pool.0;
            let (sender, worker) = {
                let mut pool = scheduler.pool.try_lock().map_err(|error| match error {
                    std::sync::TryLockError::WouldBlock => ReactorRetireError::Active,
                    std::sync::TryLockError::Poisoned(_) => ReactorRetireError::Poisoned,
                })?;
                if scheduler.state.pending.load(super::Ordering::SeqCst) != 0 {
                    return Err(ReactorRetireError::Active);
                }
                if scheduler.timers.get().is_some()
                    || pool.sender.is_none() || pool.threads.len() > 1
                    || pool.threads.first().is_some_and(|handle| handle.thread().id() == thread::current().id())
                {
                    return Err(ReactorRetireError::State);
                }
                // The separate local-IO service and its admission exist only
                // in tests; never retire this focused owner around that service.
                #[cfg(test)]
                if scheduler.local_io.get().is_some() {
                    return Err(ReactorRetireError::State);
                }
                let sender = pool.sender.take();
                let worker = pool.threads.pop();
                scheduler.workers.store(0, super::Ordering::SeqCst);
                (sender, worker)
            };
            self.sealed = true;
            self.thread = worker;
            drop(sender);
        }
        let Some(original) = self.thread.as_ref() else {
            self.settled = Some(Ok(None));
            return Ok(None);
        };
        if !crate::timer_queue::owned::physically_exited(original)? {
            return Err(ReactorRetireError::Active);
        }
        let original = self.thread.take().ok_or(ReactorRetireError::State)?;
        let id = original.thread().id();
        let settled = original.join().map(|_| Some(id)).map_err(|_| ReactorRetireError::Panicked {
            reactor: id,
            debt: crate::timer_queue::owned::ReactorDebt {
                active: 0, queued: 0, logical_running: false,
            },
        });
        self.settled = Some(settled);
        settled
    }
}

struct Producer {
    id: i64,
    body: super::ordinary_ownership::BodyReceipt,
}

pub(super) struct Turn {
    frame: Frame,
    stage: Stage,
}

enum Stage {
    Start { delay_ms: i64, admission: TimerAdmission<Ticket> },
    Ready,
}

struct Frame {
    capture: i32,
    state: Shared,
    guard: FinishGuard,
    producer: Option<Producer>,
}

impl Turn {
    pub(super) fn execute(self) {
        let Self { frame, stage } = self;
        match stage {
            Stage::Start { delay_ms, admission } => {
                if let Some(producer) = &frame.producer {
                    // Only the actual dequeued turn runs this transition.
                    // The returned ordinary authority is never given to the
                    // finite frame, whose checked scheduler owns all effects.
                    let _ = producer.body.start();
                }
                frame.arm(delay_ms, admission);
            }
            Stage::Ready => {
                let captured = frame.capture;
                frame.settle(Terminal::Completed(captured));
            }
        }
    }

    pub(super) fn reject(self) {
        let Self { frame, stage } = self;
        if matches!(&stage, Stage::Start { .. }) {
            if let Some(producer) = &frame.producer {
                producer.body.reject_offer();
            }
        }
        drop(stage);
        frame.settle(Terminal::Failed(DeadlineFailure::ServiceUnavailable));
    }
}

impl Frame {
    fn arm(self, delay_ms: i64, admission: TimerAdmission<Ticket>) {
        let at = task_delay_ms(delay_ms)
            .and_then(|ms| Instant::now().checked_add(Duration::from_millis(ms)));
        let Some(at) = at else {
            drop(admission);
            self.settle(Terminal::Failed(DeadlineFailure::OutOfRange));
            return;
        };
        {
            let mut state = self.state.lock().expect("typed deadline state");
            debug_assert_eq!(state.phase, Phase::Queued);
            if state.cancelled {
                drop(state);
                drop(admission);
                self.settle(Terminal::Cancelled);
                return;
            }
            state.phase = Phase::Armed;
            state.timer = TimerDebt::Offered;
        }
        // Cancellation between the state transition and actual linking is
        // covered by TimerQueue::register's initial cancellation scan.
        if let Err((Ticket(frame), reason)) = admission.register(at, Ticket(self)) {
            frame.state.lock().expect("typed deadline state").timer = TimerDebt::None;
            drop(admission);
            frame.settle(Terminal::Failed(reason));
        }
    }

    fn settle(self, candidate: Terminal) {
        let Self {
            capture: _, state, guard,
            producer,
        } = self;
        let outcome = {
            let mut state = state.lock().expect("typed deadline state");
            debug_assert!(!matches!(state.phase, Phase::New | Phase::Terminal(_)));
            // The state gate is the one race between cancellation and
            // typed commitment. After this mutation cancellation is late.
            let outcome = if state.cancelled { Terminal::Cancelled } else { candidate };
            state.phase = Phase::Terminal(outcome);
            outcome
        };
        if let Some(producer) = &producer {
            crate::builtins::typed_result::settle_checked_deadline(producer.id, outcome);
        }
        drop(guard);
        drop(producer);
    }
}

struct Ticket(Frame);

impl DeadlineTicket for Ticket {
    type Retirement = TimerRetirement;

    fn cancelled(&self) -> bool {
        self.0.state.lock().expect("typed deadline state").cancelled
    }

    fn finish(self) -> Option<Self::Retirement> {
        let Self(frame) = self;
        let receipt = TimerRetirement { state: frame.state.clone(), reactor: thread::current().id() };
        {
            let mut state = frame.state.lock().expect("typed deadline state");
            debug_assert_eq!(state.phase, Phase::Armed);
            state.phase = Phase::Ready;
        }
        let scheduler = frame.guard.0.clone();
        scheduler.try_enqueue(Work::TypedDeadline(Box::new(Turn { frame, stage: Stage::Ready })));
        // Dropped only after the owning timer has removed the active debt.
        Some(receipt)
    }
}

struct TimerRetirement {
    state: Shared,
    reactor: ThreadId,
}

impl Drop for TimerRetirement {
    fn drop(&mut self) {
        let mut state = self.state.lock().expect("typed deadline state");
        debug_assert_eq!(state.timer, TimerDebt::Offered);
        state.timer = TimerDebt::Retired(self.reactor);
    }
}

// These fences exist only in the fixture. No clock ratio, sleep length or
// success stdout is used to infer parking or timer retirement.
#[cfg(test)]
mod tests {
    use super::*;
    use super::super::OwnedScheduler;
    use std::sync::mpsc::{self, Receiver, Sender};

    const BOUND: Duration = Duration::from_secs(5);

    struct CancelOnDrop(Owner);

    impl Drop for CancelOnDrop {
        fn drop(&mut self) {
            let _ = self.0.cancel();
        }
    }

    fn new_owner(root: RootThread, scheduler: &Arc<Scheduler>) -> CancelOnDrop {
        CancelOnDrop(Owner::new(root, scheduler).unwrap())
    }

    fn probe(scheduler: &Scheduler) -> Receiver<(ThreadId, i32)> {
        let (send, seen) = mpsc::channel();
        scheduler.enqueue(Work::Probe(Box::new(move || {
            let _ = send.send((thread::current().id(), 6 * 7));
        })));
        seen
    }

    fn fence(scheduler: &Scheduler) -> (Receiver<ThreadId>, Sender<()>) {
        let (send, seen) = mpsc::channel();
        let (release, proceed) = mpsc::channel();
        scheduler.enqueue(Work::Probe(Box::new(move || {
            if send.send(thread::current().id()).is_ok() {
                let _ = proceed.recv_timeout(BOUND);
            }
        })));
        (seen, release)
    }

    fn await_state(owner: &Owner, predicate: impl Fn(&State) -> bool) {
        let until = Instant::now() + BOUND;
        loop {
            if predicate(&owner.state.lock().unwrap()) {
                return;
            }
            assert!(Instant::now() < until, "typed deadline transition did not arrive");
            thread::sleep(Duration::from_millis(1));
        }
    }

    fn await_reactor(owner: &mut Owner, worker: ThreadId) {
        let id = {
            await_state(owner, |s| matches!(s.timer, TimerDebt::Retired(_)));
            let TimerDebt::Retired(id) = owner.state.lock().unwrap().timer else {
                unreachable!();
            };
            id
        };
        assert_ne!(id, worker);
        assert_eq!(
            owner.retire_timer_until(Instant::now() + BOUND),
            Ok(ReactorRetirement::Joined(id))
        );
    }

    #[test]
    fn typed_deadline_hands_one_frame_back_to_one_worker_and_arbitrates_cancellation() {
        let root = RootThread::capture().unwrap();
        let pool = OwnedScheduler::new(1, Arc::default());
        let scheduler = pool.0.clone();

        let (held, resume) = fence(&scheduler);
        let worker = held.recv_timeout(BOUND).unwrap();
        let mut before_owner = new_owner(root, &scheduler);
        let before = &mut before_owner.0;
        assert!(before.submit(&scheduler, 17, 0));
        assert_eq!(before.cancel(), Cancel::Requested);
        resume.send(()).unwrap();
        assert_eq!(probe(&scheduler).recv_timeout(BOUND).unwrap(), (worker, 42));
        assert_eq!(before.terminal(), Some(Terminal::Cancelled));
        assert_eq!(before.retire_timer_until(Instant::now()), Ok(ReactorRetirement::NeverStarted));

        let mut armed_owner = new_owner(root, &scheduler);
        let armed = &mut armed_owner.0;
        assert!(armed.submit(&scheduler, 18, crate::ir::MAX_TASK_DELAY_MS));
        // This Probe is later in the same real queue and runs after arm
        // linked the far-due deadline, with the first task still pending.
        assert_eq!(probe(&scheduler).recv_timeout(BOUND).unwrap(), (worker, 42));
        assert_eq!(armed.state.lock().unwrap().phase, Phase::Armed);
        assert_eq!(armed.retire_timer_until(Instant::now()), Err(ReactorRetireError::Active));
        assert!(!armed.submit(&scheduler, 99, 0));
        assert_eq!(armed.cancel(), Cancel::Requested);
        await_state(armed, |s| s.phase == Phase::Terminal(Terminal::Cancelled));
        await_reactor(armed, worker);

        let (held, resume) = fence(&scheduler);
        assert_eq!(held.recv_timeout(BOUND).unwrap(), worker);
        let mut ready_owner = new_owner(root, &scheduler);
        let ready = &mut ready_owner.0;
        assert!(ready.submit(&scheduler, i32::MAX, 0));
        // This fence is queued before Start can enqueue its ready turn.
        let (ready_held, ready_resume) = fence(&scheduler);
        resume.send(()).unwrap();
        assert_eq!(ready_held.recv_timeout(BOUND).unwrap(), worker);
        await_state(ready, |s| s.phase == Phase::Ready);
        assert_eq!(ready.cancel(), Cancel::Requested);
        ready_resume.send(()).unwrap();
        await_state(ready, |s| s.phase == Phase::Terminal(Terminal::Cancelled));
        await_reactor(ready, worker);

        let mut committed_owner = new_owner(root, &scheduler);
        let committed = &mut committed_owner.0;
        let receipt = committed.timer.probe_retirement();
        assert!(committed.submit(&scheduler, i32::MIN, 0));
        assert_eq!(receipt.terminal.recv_timeout(BOUND).unwrap(), 1);
        await_state(committed, |s| s.phase == Phase::Terminal(Terminal::Completed(i32::MIN)));
        assert_eq!(committed.cancel(), Cancel::AlreadyTerminal);
        // The entire terminal result exists, but physical custody has not
        // been retired, and the owner must not confuse the two facts.
        assert_eq!(committed.state.lock().unwrap().timer, TimerDebt::Offered);
        assert_eq!(committed.retire_timer_until(Instant::now()), Err(ReactorRetireError::Active));
        receipt.release.send(()).unwrap();
        assert_eq!(receipt.retired.recv_timeout(BOUND).unwrap(), 0);
        await_reactor(committed, worker);
        assert_eq!(committed.terminal(), Some(Terminal::Completed(i32::MIN)));

        let mut invalid_owner = new_owner(root, &scheduler);
        let invalid = &mut invalid_owner.0;
        assert!(invalid.submit(&scheduler, 1, -1));
        assert_eq!(probe(&scheduler).recv_timeout(BOUND).unwrap(), (worker, 42));
        assert_eq!(invalid.terminal(), Some(Terminal::Failed(DeadlineFailure::OutOfRange)));
        assert_eq!(invalid.retire_timer_until(Instant::now()), Ok(ReactorRetirement::NeverStarted));

        assert_eq!(scheduler.state.pending.load(super::super::Ordering::SeqCst), 0);
        assert_eq!(pool.finish_already_quiet(), Some((1, 0)));

        let mut closed_owner = new_owner(root, &scheduler);
        let closed = &mut closed_owner.0;
        assert!(!closed.submit(&scheduler, 25, 0));
        assert_eq!(closed.terminal(), Some(Terminal::Failed(DeadlineFailure::ServiceUnavailable)));
        assert_eq!(closed.retire_timer_until(Instant::now()), Ok(ReactorRetirement::NeverStarted));
        assert_eq!(scheduler.state.pending.load(super::super::Ordering::SeqCst), 0);
    }
}
