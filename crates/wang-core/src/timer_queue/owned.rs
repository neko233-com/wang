//! One-shot private timer custody for a future checked typed root.
//! This adapter does not grant typed deadline execution.

use super::{Admission, DeadlineTicket, TimerQueue};
use crate::ir::DeadlineFailure;
use std::{
    sync::{Arc, TryLockError, Weak},
    thread::{self, JoinHandle, ThreadId},
    time::{Duration, Instant},
};

pub(crate) struct OwnedTimer<T> {
    queue: Arc<TimerQueue<T>>,
    settled: Option<Result<ReactorRetirement, ReactorRetireError>>,
}

/// Weak custody can submit the one deadline, but cannot join, keep the
/// service alive, or open another generation after its owner seals it.
pub(crate) struct TimerAdmission<T>(Weak<TimerQueue<T>>);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ReactorRetirement {
    NeverStarted,
    Joined(ThreadId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ReactorRetireError {
    Active,
    Timeout,
    State,
    Poisoned,
    WaitFailed(u32),
    Unsupported,
    Panicked { reactor: ThreadId, debt: ReactorDebt },
    AbnormalExit { reactor: ThreadId, debt: ReactorDebt },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ReactorDebt {
    pub(crate) active: usize,
    pub(crate) queued: usize,
    pub(crate) logical_running: bool,
}

impl ReactorDebt {
    fn is_quiet(self) -> bool {
        self.active == 0 && self.queued == 0 && !self.logical_running
    }
}

impl<T> Clone for TimerAdmission<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: DeadlineTicket> TimerAdmission<T> {
    pub(crate) fn register(
        &self,
        at: Instant,
        ticket: T,
    ) -> Result<(), (T, DeadlineFailure)> {
        if !cfg!(all(windows, target_arch = "x86_64")) {
            return Err((ticket, DeadlineFailure::ServiceUnavailable));
        }
        let Some(queue) = self.0.upgrade() else {
            return Err((ticket, DeadlineFailure::ServiceUnavailable));
        };
        let Ok(state) = queue.state.lock() else {
            return Err((ticket, DeadlineFailure::ServiceUnavailable));
        };
        queue.register_locked(state, at, ticket)
    }

    /// Flags are published before this call. A live weak admission cannot
    /// bypass the timer gate, even if registration and cancellation race.
    pub(crate) fn cancellation_changed(&self) -> bool {
        let Some(queue) = self.0.upgrade() else {
            return false;
        };
        let Ok(_state) = queue.state.lock() else {
            return false;
        };
        queue.changed.notify_all();
        true
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn try_cancellation_changed(&self) -> Result<bool, ReactorRetireError> {
        let queue = self.0.upgrade().ok_or(ReactorRetireError::State)?;
        let _state = match queue.state.try_lock() {
            Ok(state) => state,
            Err(TryLockError::WouldBlock) => return Ok(false),
            Err(TryLockError::Poisoned(_)) => return Err(ReactorRetireError::Poisoned),
        };
        queue.changed.notify_all();
        Ok(true)
    }
}

impl<T: DeadlineTicket> OwnedTimer<T> {
    #[cfg(test)]
    pub(crate) fn probe_retirement(&self) -> super::RetirementProbe {
        self.queue.probe_retirement()
    }

    #[cfg(test)]
    pub(crate) fn original_thread_fixture(&self) -> Option<ThreadId> {
        let state = self.queue.state.try_lock().ok()?;
        state.thread.as_ref().map(|original| original.thread().id())
    }

    pub(crate) fn new() -> (Self, TimerAdmission<T>) {
        let queue = TimerQueue::new_with_admission(Admission::OwnedUnused);
        let admission = TimerAdmission(Arc::downgrade(&queue));
        (Self { queue, settled: None }, admission)
    }

    /// Called only after the caller's checked ownership ledger is quiet.
    /// An active refusal leaves admission alone. A quiet service, including
    /// a timed-out one, stays sealed and retains its original handle until
    /// an authenticated physical completion. Keep this owner on timeout.
    pub(crate) fn retire_idle_until(
        &mut self,
        until: Instant,
    ) -> Result<ReactorRetirement, ReactorRetireError> {
        self.retire(until, true)
    }

    /// A live task/receipt is normally a refusal, but its reactor can
    /// already have died before releasing that debt. Only report and settle
    /// a physically proven abnormal exit here; never retire a healthy idle
    /// service before the root has separately proved its logical custody.
    pub(crate) fn observe_failed_exit(
        &mut self,
    ) -> Result<ReactorRetirement, ReactorRetireError> {
        self.retire(Instant::now(), false)
    }

    fn retire(
        &mut self,
        until: Instant,
        allow_natural: bool,
    ) -> Result<ReactorRetirement, ReactorRetireError> {
        if let Some(settled) = self.settled {
            return if !allow_natural && settled.is_ok() {
                Err(ReactorRetireError::Active)
            } else {
                settled
            };
        }
        // No unbounded mutex or Condvar reacquisition. Logical idle can
        // precede OS exit; a panic can precede the logical-idle transition.
        let (original, debt) = loop {
            match self.queue.state.try_lock() {
                Ok(mut state) => {
                    if !matches!(state.admission, Admission::OwnedUnused | Admission::OwnedUsed | Admission::OwnedSealed) {
                        return Err(ReactorRetireError::State);
                    }
                    let debt = ReactorDebt {
                        active: state.active,
                        queued: state.deadlines.queue.len(),
                        logical_running: state.running,
                    };
                    if !allow_natural && debt.is_quiet() {
                        return Err(ReactorRetireError::Active);
                    }
                    match state.thread.as_ref() {
                        None if !debt.is_quiet() => return Err(ReactorRetireError::State),
                        None => {
                            state.admission = Admission::OwnedSealed;
                            self.settled = Some(Ok(ReactorRetirement::NeverStarted));
                            return Ok(ReactorRetirement::NeverStarted);
                        }
                        Some(handle) if physically_exited(handle)? => {
                            state.admission = Admission::OwnedSealed;
                            let original = state.thread.take().ok_or(ReactorRetireError::State)?;
                            break (original, debt);
                        }
                        Some(_) if debt.active != 0 || debt.queued != 0 || !allow_natural => {
                            return Err(ReactorRetireError::Active);
                        }
                        Some(_) => {
                            // Proven service-idle tail, not active work. Keep
                            // this exact handle sealed across a timed-out wait.
                            state.admission = Admission::OwnedSealed;
                        }
                    }
                }
                Err(TryLockError::Poisoned(_)) => return Err(ReactorRetireError::Poisoned),
                Err(TryLockError::WouldBlock) if !allow_natural => {
                    return Err(ReactorRetireError::Active);
                }
                Err(TryLockError::WouldBlock) => {}
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(ReactorRetireError::Timeout);
            }
            thread::sleep(left.min(Duration::from_millis(1)));
        };
        // The original handle was physically signalled, and only this owner
        // could take it. Preserve the debt even after the one OS join; root
        // retirement must not reinterpret a failed reactor as natural.
        let reactor = original.thread().id();
        let settled = match original.join() {
            Ok(()) if debt.is_quiet() => Ok(ReactorRetirement::Joined(reactor)),
            Ok(()) => Err(ReactorRetireError::AbnormalExit { reactor, debt }),
            Err(_) => Err(ReactorRetireError::Panicked { reactor, debt }),
        };
        self.settled = Some(settled);
        settled
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl<T: DeadlineTicket> TimerQueue<T> {
    // Sole caller: the authenticated ordinary error root after its ledger
    // closed. This ordinary queue remains a different admission authority.
    pub(crate) fn try_retire_ordinary_error(&self) -> Result<ReactorRetirement, ReactorRetireError> {
        let mut state = self.state.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => ReactorRetireError::Active,
            TryLockError::Poisoned(_) => ReactorRetireError::Poisoned,
        })?;
        if !matches!(state.admission, Admission::Ordinary | Admission::OrdinarySealed) {
            return Err(ReactorRetireError::State);
        }
        let debt = ReactorDebt {
            active: state.active, queued: state.deadlines.queue.len(), logical_running: state.running,
        };
        if debt.active != 0 || debt.queued != 0 {
            return Err(ReactorRetireError::Active);
        }
        // Seal before polling, including at timeout. No later registration
        // can start another generation through this queue.
        state.admission = Admission::OrdinarySealed;
        let Some(original) = state.thread.as_ref() else {
            return if debt.is_quiet() { Ok(ReactorRetirement::NeverStarted) }
                else { Err(ReactorRetireError::State) };
        };
        if !physically_exited(original)? {
            return Err(ReactorRetireError::Active);
        }
        let original = state.thread.take().ok_or(ReactorRetireError::State)?;
        let reactor = original.thread().id();
        drop(state);
        match original.join() {
            Ok(()) if debt.is_quiet() => Ok(ReactorRetirement::Joined(reactor)),
            Ok(()) => Err(ReactorRetireError::AbnormalExit { reactor, debt }),
            Err(_) => Err(ReactorRetireError::Panicked { reactor, debt }),
        }
    }

    #[cfg(test)]
    pub(crate) fn fence_ordinary_idle_exit(&self) -> (
        std::sync::mpsc::Receiver<ThreadId>, std::sync::mpsc::Sender<()>,
    ) {
        let (at, entered) = std::sync::mpsc::channel();
        let (release, proceed) = std::sync::mpsc::channel();
        let mut state = self.state.lock().expect("ordinary reactor fixture");
        assert_eq!(state.admission, Admission::Ordinary);
        assert!(state.running && state.thread.is_some() && state.active > 0);
        assert!(state.owned_idle_exit.replace((at, proceed)).is_none());
        (entered, release)
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) fn physically_exited(original: &JoinHandle<()>) -> Result<bool, ReactorRetireError> {
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn WaitForSingleObject(handle: usize, millis: u32) -> u32;
    }
    // SAFETY: the borrowed JoinHandle owns the original thread handle
    // throughout this zero-time wait; the OS call does not close it.
    match unsafe { WaitForSingleObject(original.as_raw_handle() as usize, 0) } {
        0 => Ok(true),    // WAIT_OBJECT_0
        258 => Ok(false), // WAIT_TIMEOUT
        status => Err(ReactorRetireError::WaitFailed(status)),
    }
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
fn physically_exited(_: &JoinHandle<()>) -> Result<bool, ReactorRetireError> {
    Err(ReactorRetireError::Unsupported)
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
mod tests {
    use super::*;
    use std::sync::mpsc::{self, Receiver, Sender};

    const BOUND: Duration = Duration::from_secs(5);

    #[derive(Debug)]
    struct ThreadExit {
        entered: Sender<()>,
        release: Receiver<()>,
    }

    impl Drop for ThreadExit {
        fn drop(&mut self) {
            if self.entered.send(()).is_ok() {
                let _ = self.release.recv_timeout(BOUND);
            }
        }
    }

    thread_local! {
        static OS_EXIT: std::cell::RefCell<Option<ThreadExit>> = const { std::cell::RefCell::new(None) };
    }

    #[derive(Debug)]
    struct Ticket {
        id: usize,
        delivery: Option<(Sender<ThreadId>, Receiver<()>, ThreadExit)>,
    }

    impl DeadlineTicket for Ticket {
        type Retirement = ();

        fn cancelled(&self) -> bool {
            false
        }

        fn finish(self) -> Option<Self::Retirement> {
            let (entered, release, exit) = self.delivery.expect("unexpected ticket delivered");
            OS_EXIT.with(|slot| assert!(slot.borrow_mut().replace(exit).is_none()));
            entered.send(thread::current().id()).unwrap();
            release.recv_timeout(BOUND).unwrap();
            Some(())
        }
    }

    fn assert_refused(admission: &TimerAdmission<Ticket>, id: usize) {
        let (ticket, failure) = admission
            .register(Instant::now(), Ticket { id, delivery: None })
            .unwrap_err();
        assert_eq!(ticket.id, id);
        assert!(matches!(failure, DeadlineFailure::ServiceUnavailable));
    }

    #[test]
    fn owned_timer_joins_exact_original_reactor_only_after_physical_exit() {
        let (mut owner, admission) = OwnedTimer::new();
        let (active_tx, active_rx) = mpsc::channel();
        let (finish_tx, finish_rx) = mpsc::channel();
        let (idle_tx, idle_rx) = mpsc::channel();
        let (exit_tx, exit_rx) = mpsc::channel();
        let (tls_tx, tls_rx) = mpsc::channel();
        let (tls_release_tx, tls_release_rx) = mpsc::channel();
        owner.queue.state.lock().unwrap().owned_idle_exit = Some((idle_tx, exit_rx));
        admission
            .register(
                Instant::now(),
                Ticket {
                    id: 1,
                    delivery: Some((
                        active_tx,
                        finish_rx,
                        ThreadExit { entered: tls_tx, release: tls_release_rx },
                    )),
                },
            )
            .unwrap();
        let original = active_rx.recv_timeout(BOUND).unwrap();
        assert_ne!(original, thread::current().id());
        assert_eq!(owner.retire_idle_until(Instant::now()), Err(ReactorRetireError::Active));
        assert_eq!(owner.queue.state.lock().unwrap().admission, Admission::OwnedUsed);
        finish_tx.send(()).unwrap();
        assert_eq!(idle_rx.recv_timeout(BOUND).unwrap(), original);
        assert_eq!(owner.retire_idle_until(Instant::now()), Err(ReactorRetireError::Timeout));
        {
            let state = owner.queue.state.lock().unwrap();
            assert_eq!(state.admission, Admission::OwnedSealed);
            assert!(!state.running);
            assert_eq!(state.active, 0);
            assert_eq!(state.thread.as_ref().unwrap().thread().id(), original);
        }
        assert_refused(&admission, 2);
        exit_tx.send(()).unwrap();
        // The Rust reactor function has returned; its OS thread is still
        // inside TLS destruction. is_finished() alone does not prove exit.
        tls_rx.recv_timeout(BOUND).unwrap();
        assert_eq!(owner.retire_idle_until(Instant::now()), Err(ReactorRetireError::Timeout));
        tls_release_tx.send(()).unwrap();
        let joined = Ok(ReactorRetirement::Joined(original));
        assert_eq!(owner.retire_idle_until(Instant::now() + BOUND), joined);
        assert!(owner.queue.state.lock().unwrap().thread.is_none());
        assert_eq!(owner.retire_idle_until(Instant::now()), joined);
        drop(owner);
        assert!(admission.0.upgrade().is_none());
        assert_refused(&admission, 3);

        let (mut unused, admission) = OwnedTimer::new();
        assert_eq!(unused.retire_idle_until(Instant::now()), Ok(ReactorRetirement::NeverStarted));
        assert_refused(&admission, 4);
    }

    #[derive(Debug)]
    #[cfg(panic = "unwind")]
    struct PanicTicket {
        entered: Sender<ThreadId>,
        panic_now: Receiver<()>,
    }

    #[cfg(panic = "unwind")]
    impl DeadlineTicket for PanicTicket {
        type Retirement = ();

        fn cancelled(&self) -> bool {
            false
        }

        fn finish(self) -> Option<Self::Retirement> {
            self.entered.send(thread::current().id()).unwrap();
            self.panic_now.recv_timeout(BOUND).unwrap();
            panic!("fixture: panic before service active decrement");
        }
    }

    #[test]
    #[cfg(panic = "unwind")]
    fn owned_timer_joins_panicked_original_with_unretired_service_debt() {
        let (mut owner, admission) = OwnedTimer::new();
        let (entered, seen) = mpsc::channel();
        let (panic_tx, panic_now) = mpsc::channel();
        admission.register(Instant::now(), PanicTicket { entered, panic_now }).unwrap();
        let original = seen.recv_timeout(BOUND).unwrap();
        assert_ne!(original, thread::current().id());
        assert_eq!(owner.retire_idle_until(Instant::now()), Err(ReactorRetireError::Active));
        assert_eq!(owner.observe_failed_exit(), Err(ReactorRetireError::Active));
        {
            let state = owner.queue.state.lock().unwrap();
            assert_eq!(state.admission, Admission::OwnedUsed);
            assert_eq!(state.thread.as_ref().unwrap().thread().id(), original);
        }
        panic_tx.send(()).unwrap();
        let expected = Err(ReactorRetireError::Panicked {
            reactor: original,
            debt: ReactorDebt { active: 1, queued: 0, logical_running: true },
        });
        let until = Instant::now() + BOUND;
        loop {
            let outcome = owner.observe_failed_exit();
            if outcome != Err(ReactorRetireError::Active) {
                assert_eq!(outcome, expected);
                break;
            }
            assert!(Instant::now() < until, "physical panic retirement never arrived");
            thread::sleep(Duration::from_millis(1));
        }
        {
            // Physical custody has been settled; abnormal service debt has
            // not silently been converted to idle or advertised as clean.
            let state = owner.queue.state.lock().unwrap();
            assert_eq!(state.active, 1);
            assert!(state.running);
            assert_eq!(state.admission, Admission::OwnedSealed);
            assert!(state.thread.is_none());
        }
        assert_eq!(owner.retire_idle_until(Instant::now()), expected);
        let (unexpected, _) = mpsc::channel();
        let (_, never) = mpsc::channel();
        let refusal = admission.register(
            Instant::now(),
            PanicTicket { entered: unexpected, panic_now: never },
        );
        assert!(matches!(refusal, Err((_, DeadlineFailure::ServiceUnavailable))));
    }
}
