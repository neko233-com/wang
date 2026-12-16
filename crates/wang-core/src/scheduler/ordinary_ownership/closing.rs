//! Private close of a single actually admitted VM ownership domain.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use super::Ledger;
use crate::source::Diagnostic;

#[derive(Clone)]
pub(super) enum Wake {
    Frame(Weak<crate::builtins::ResumeRegistration>),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    Receive(Weak<crate::builtins::ordinary_receive::Registration>),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    Deadline(Weak<super::super::TimerQueue>),
}

/// Linear authority to close this ledger; workers never receive it.
pub(crate) struct CloseScope(Arc<Ledger>);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DrainStatus {
    Quiet,
    TimedOut,
}

pub(crate) struct ErrorDrain {
    pub(crate) status: DrainStatus,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

impl CloseScope {
    pub(super) fn new(ledger: Arc<Ledger>) -> Self {
        Self(ledger)
    }

    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn try_close_deadline_fixture(&self) -> Result<bool, ()> {
        let mut state = match self.0.0.try_lock() {
            Ok(state) => state,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(false),
            Err(std::sync::TryLockError::Poisoned(_)) => return Err(()),
        };
        state.closing = true;
        self.0.2.store(true, Ordering::SeqCst);
        Ok(state.quiet())
    }

    /// Keep the original error. No successful result or reuse permit is
    /// produced by expiration. The grace controls the one condition wait,
    /// not host preemption or the OS's wall-clock scheduling latency.
    pub(crate) fn on_error(self, original: Diagnostic, grace: Duration) -> ErrorDrain {
        let started = Instant::now();
        let ledger = self.0;
        let wakes = {
            let mut state = ledger.0.lock().expect("ordinary ownership ledger");
            assert!(!state.closing, "linear root close");
            state.closing = true;
            ledger.2.store(true, Ordering::SeqCst);
            if state.quiet() {
                return ErrorDrain { status: DrainStatus::Quiet, diagnostics: vec![original] };
            }
            state.live.values().filter_map(|row| row.wake.clone()).collect::<Vec<_>>()
        };

        // Only concrete locators from this domain. Never call public
        // Task.Cancel, flip caller tokens, mutate an observed dependency,
        // or hold the ownership gate across a wake.
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        let mut pulsed = std::collections::HashSet::new();
        for wake in wakes {
            match wake {
                Wake::Frame(registration) => {
                    if let Some(registration) = registration.upgrade() {
                        registration.cancel_for_scope();
                    }
                }
                #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
                Wake::Receive(registration) => {
                    if let Some(registration) = registration.upgrade() {
                        registration.cancel();
                    }
                }
                #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
                Wake::Deadline(service) => {
                    if let Some(service) = service.upgrade() {
                        if pulsed.insert(Arc::as_ptr(&service)) {
                            service.cancellation_changed();
                        }
                    }
                }
            }
        }

        let mut state = ledger.0.lock().expect("ordinary ownership ledger");
        loop {
            let remaining = grace.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                break;
            }
            if state.quiet() {
                return ErrorDrain { status: DrainStatus::Quiet, diagnostics: vec![original] };
            }
            (state, _) = ledger.1.wait_timeout(state, remaining).expect("ordinary ownership wait");
        }
        ErrorDrain {
            status: DrainStatus::TimedOut,
            diagnostics: vec![
                original,
                Diagnostic::error_code(None, crate::Span::default(), "E_ROOT_DRAIN_TIMEOUT",
                    "owned VM work did not retire within the root cleanup budget"),
            ],
        }
    }
}
