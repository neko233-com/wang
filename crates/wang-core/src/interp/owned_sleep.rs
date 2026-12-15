//! Time.SleepMs keeps the legacy host call, except for a positive wait by
//! an authenticated ordinary StdHost worker belonging to a live root domain.

use super::{Host, RuntimeError, Span, Vm};
#[cfg(not(target_arch = "wasm32"))]
use crate::host::StdHost;
#[cfg(not(target_arch = "wasm32"))]
use crate::scheduler::ordinary_ownership::Authority;

#[cfg(not(target_arch = "wasm32"))]
impl Vm<StdHost> {
    // Only the standard scheduler's actual ordinary Job installs this
    // worker authority. A caller-supplied Host cannot acquire this route.
    pub(crate) fn enter_ordinary_worker(&mut self, owner: Authority) {
        assert!(self.in_worker && self.ordinary_owner.is_none());
        assert!(owner.worker_id().is_some_and(|id| self.current_task == Some(id)));
        self.ordinary_owner = Some(owner);
    }
}

impl<H: Host> Vm<H> {
    pub(crate) fn sleep_builtin(&mut self, ms: i64, module: usize, span: Span) -> Result<(), RuntimeError> {
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if ms > 0 && i32::try_from(ms).is_ok() && self.in_worker {
            if let (Some(id), Some(owner), Some(cancel)) =
                (self.current_task, self.ordinary_owner.as_ref(), self.cancel_flag.as_ref())
            {
                if owner.owns_worker_scope_signal(id, cancel) {
                    use std::time::{Duration, Instant};

                    const SLICE_MS: u64 = 5;
                    let duration = Duration::from_millis(ms as u64);
                    let started = Instant::now();
                    #[cfg(test)]
                    let mut observed = false;
                    loop {
                        // Do not consume, set, or poll a caller token, a
                        // foreign Task or an inherited parent scope signal.
                        if cancel.scope_is_closed() {
                            return Err(RuntimeError::new(module, span, "coroutine cancelled"));
                        }
                        let remaining = duration.saturating_sub(started.elapsed());
                        if remaining.is_zero() {
                            return Ok(());
                        }
                        // Keep a single monotonic bound, not a restarted
                        // wait for each slice. Round a fractional ms up at
                        // the existing integer-millisecond host boundary.
                        let slice_ns = remaining.as_nanos().min(u128::from(SLICE_MS) * 1_000_000);
                        self.host.sleep_ms(slice_ns.div_ceil(1_000_000) as u64);
                        #[cfg(test)]
                        if !observed {
                            // Evidence of an actual completed host wait
                            // slice, not just a queued or entered Job.
                            owner.note_sleep_wait(id);
                            observed = true;
                        }
                    }
                }
            }
        }

        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        let _ = (module, span);
        self.host.sleep_ms(ms.max(0) as u64);
        Ok(())
    }
}
