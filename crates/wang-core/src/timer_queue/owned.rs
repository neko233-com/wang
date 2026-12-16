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
    Panicked(ThreadId),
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
}

impl<T: DeadlineTicket> OwnedTimer<T> {
    #[cfg(test)]
    pub(crate) fn probe_retirement(&self) -> super::RetirementProbe {
        self.queue.probe_retirement()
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
        if let Some(settled) = self.settled {
            return settled;
        }
        // Do not take an unbounded mutex or Condvar reacquisition. The
        // logical-idle notification also precedes actual OS thread exit.
        let original = loop {
            match self.queue.state.try_lock() {
                Ok(mut state) => {
                    if state.admission == Admission::Ordinary {
                        return Err(ReactorRetireError::State);
                    }
                    if state.active != 0 || state.deadlines.next().is_some() {
                        return Err(ReactorRetireError::Active);
                    }
                    state.admission = Admission::OwnedSealed;
                    match state.thread.as_ref() {
                        None if state.running => return Err(ReactorRetireError::State),
                        None => {
                            self.settled = Some(Ok(ReactorRetirement::NeverStarted));
                            return Ok(ReactorRetirement::NeverStarted);
                        }
                        Some(handle) if physically_exited(handle)? => {
                            if state.running {
                                return Err(ReactorRetireError::State);
                            }
                            break state.thread.take().ok_or(ReactorRetireError::State)?;
                        }
                        Some(_) => {}
                    }
                }
                Err(TryLockError::Poisoned(_)) => return Err(ReactorRetireError::Poisoned),
                Err(TryLockError::WouldBlock) => {}
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(ReactorRetireError::Timeout);
            }
            thread::sleep(left.min(Duration::from_millis(1)));
        };
        // Only the service owner can take this handle, and the OS already
        // signalled the underlying thread. Join outside the service mutex.
        let id = original.thread().id();
        let settled = match original.join() {
            Ok(()) => Ok(ReactorRetirement::Joined(id)),
            Err(_) => Err(ReactorRetireError::Panicked(id)),
        };
        self.settled = Some(settled);
        settled
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn physically_exited(original: &JoinHandle<()>) -> Result<bool, ReactorRetireError> {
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
}
