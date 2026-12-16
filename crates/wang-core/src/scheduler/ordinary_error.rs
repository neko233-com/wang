//! Original physical custody after a one-shot ordinary CLI error.

use super::{OwnedScheduler, Ordering};
use crate::timer_queue::owned::{physically_exited, ReactorRetireError, ReactorRetirement};
use std::{
    sync::TryLockError,
    thread::{self, JoinHandle, ThreadId},
    time::{Duration, Instant},
};

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Debt {
    Timeout,
    State,
    Physical(ReactorRetireError),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Retirement {
    pub(crate) timer: ReactorRetirement,
    pub(crate) joined: usize,
    pub(crate) panicked: usize,
}

/// Holds the existing scheduler authority and any worker handles moved out of
/// the pool. A bounded return alone never acknowledges or releases custody.
#[must_use = "retain the original ordinary root while retirement remains unproved"]
pub(crate) struct ErrorOwner<'a> {
    pool: &'a mut OwnedScheduler,
    thread: ThreadId,
    timer: Option<ReactorRetirement>,
    workers: Option<Vec<JoinHandle<()>>>,
    joined: usize,
    panicked: usize,
}

impl OwnedScheduler {
    pub(crate) fn ordinary_error_owner(&mut self) -> ErrorOwner<'_> {
        ErrorOwner {
            pool: self, thread: thread::current().id(), timer: None, workers: None,
            joined: 0, panicked: 0,
        }
    }

    #[cfg(test)]
    pub(crate) fn fence_ordinary_worker_exit(&self) -> (
        std::sync::mpsc::Receiver<ThreadId>,
        std::sync::mpsc::Sender<()>,
        Vec<(ThreadId, std::os::windows::io::OwnedHandle)>,
    ) {
        use std::os::windows::io::AsHandle;
        let (entered, event) = std::sync::mpsc::channel();
        let (release, clear) = std::sync::mpsc::channel();
        let pool = self.0.pool.lock().expect("worker pool");
        let originals = pool.threads.iter().map(|worker| {
            (worker.thread().id(), worker.as_handle().try_clone_to_owned().expect("duplicate observation handle"))
        }).collect();
        let mut fence = self.0.state.worker_exit_fence.lock().expect("single worker exit fence");
        assert!(fence.replace((entered, clear)).is_none());
        (event, release, originals)
    }

    #[cfg(test)]
    pub(crate) fn fence_ordinary_error_timer(&self) -> (
        std::sync::mpsc::Receiver<ThreadId>, std::sync::mpsc::Sender<()>,
    ) {
        self.0.timers.get().expect("checked ordinary timer started").fence_ordinary_idle_exit()
    }
}

impl ErrorOwner<'_> {
    fn advance(&mut self) -> Result<Option<Retirement>, Debt> {
        if self.thread != thread::current().id() {
            return Err(Debt::State);
        }
        let scheduler = &self.pool.0;
        let timer = match self.timer {
            Some(proof) => proof,
            None => {
                let proof = if let Some(service) = scheduler.timers.get() {
                    match service.try_retire_ordinary_error() {
                        Ok(proof) => proof,
                        Err(ReactorRetireError::Active) => return Ok(None),
                        Err(error) => return Err(Debt::Physical(error)),
                    }
                } else {
                    // Timerless work still owes the original worker handles.
                    ReactorRetirement::NeverStarted
                };
                self.timer = Some(proof);
                proof
            }
        };
        if self.workers.is_none() {
            let mut pool = match scheduler.pool.try_lock() {
                Ok(pool) => pool,
                Err(TryLockError::WouldBlock) => return Ok(None),
                Err(TryLockError::Poisoned(_)) => return Err(Debt::State),
            };
            if scheduler.state.pending.load(Ordering::SeqCst) != 0 {
                return Ok(None);
            }
            #[cfg(test)]
            if scheduler.local_io.get().is_some() {
                return Err(Debt::State);
            }
            if pool.threads.iter().any(|worker| worker.thread().id() == self.thread) {
                return Err(Debt::State);
            }
            let sender = pool.sender.take().ok_or(Debt::State)?;
            self.workers = Some(std::mem::take(&mut pool.threads));
            scheduler.workers.store(0, Ordering::SeqCst);
            drop(pool);
            drop(sender);
        }
        let waiting = self.workers.as_mut().ok_or(Debt::State)?;
        let mut index = 0;
        while index < waiting.len() {
            if physically_exited(&waiting[index]).map_err(Debt::Physical)? {
                let original = waiting.swap_remove(index);
                self.joined += 1;
                self.panicked += usize::from(original.join().is_err());
            } else {
                index += 1;
            }
        }
        Ok(waiting.is_empty().then_some(Retirement {
            timer, joined: self.joined, panicked: self.panicked,
        }))
    }

    /// Only called after the ordinary root has positively proved its own
    /// ledger Quiet. Repeated fixture waits retain these same original handles.
    pub(crate) fn retire_until(&mut self, until: Instant) -> Result<Retirement, Debt> {
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Debt::Timeout);
            }
            if let Some(proof) = self.advance()? {
                return if Instant::now() < until { Ok(proof) } else { Err(Debt::Timeout) };
            }
            let left = until.saturating_duration_since(Instant::now());
            thread::sleep(left.min(Duration::from_millis(1)));
        }
    }
}
