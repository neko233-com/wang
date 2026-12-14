//! Private trial: ordinary handled jobs and direct timers in one native VM run.
//! A task handle observes the result; it never holds the invocation alive.
use crate::builtins::TaskCancellation;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

#[derive(Default)]
struct Gate {
    closed: bool,
    next: u64,
    // None is a reservation before the Task state exists. A close racing
    // registration still waits for the reservation and cancels it on bind.
    live: HashMap<u64, Option<Arc<TaskCancellation>>>,
}

#[derive(Default)]
pub(crate) struct RootInvocation {
    gate: Mutex<Gate>,
    retired: Condvar,
}

/// Not cloneable: the reservation becomes the Job or timer's last guard.
/// Dropping a reservation before publication is also the rollback path.
pub(crate) struct Admission {
    owner: Arc<RootInvocation>,
    key: u64,
}

impl RootInvocation {
    pub(crate) fn reserve(self: &Arc<Self>) -> Option<Admission> {
        let mut gate = self.gate.lock().expect("root admission poisoned");
        if gate.closed {
            return None;
        }
        let key = gate.next;
        gate.next = key.checked_add(1)?;
        gate.live.insert(key, None);
        Some(Admission {
            owner: self.clone(),
            key,
        })
    }

    pub(crate) fn close_and_wait(
        &self,
        until: Instant,
        _scheduler: Option<&super::Scheduler>,
    ) -> bool {
        {
            let mut gate = self.gate.lock().expect("root admission poisoned");
            gate.closed = true;
            // Only atomic requests under this lock. Never acquire a task,
            // channel or scheduler lock, run destructors, or dispatch here.
            for flag in gate.live.values().flatten() {
                flag.request_root_cancel();
            }
        }
        // Select uses a versioned pulse. Ordinary channel waits and Join
        // already recheck cancellation at bounded intervals.
        crate::builtins::wake_channel_waiters();
        // Never scan the process-wide service list. Only the originating
        // scheduler can own these deadlines. A ticket bound after this pulse
        // observes closed, and register() checks it even on a non-head insert.
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if let Some(service) = _scheduler.and_then(|s| s.timers.get()) {
            service.cancellation_changed();
        }
        let mut gate = self.gate.lock().expect("root admission poisoned");
        while !gate.live.is_empty() {
            let Some(left) = until.checked_duration_since(Instant::now()) else {
                return false;
            };
            gate = self
                .retired
                .wait_timeout(gate, left)
                .expect("root drain poisoned")
                .0;
        }
        true
    }

    pub(crate) fn is_quiet(&self) -> bool {
        let gate = self.gate.lock().expect("root admission poisoned");
        gate.closed && gate.live.is_empty()
    }
}

impl Admission {
    pub(crate) fn bind(&mut self, flag: &Arc<TaskCancellation>) {
        let mut gate = self.owner.gate.lock().expect("root admission poisoned");
        if gate.closed {
            // Not visible to a worker yet; there is no parked waiter to wake.
            flag.request_root_cancel();
        }
        let slot = gate.live.get_mut(&self.key).expect("lost root reservation");
        assert!(slot.is_none(), "reused root reservation");
        *slot = Some(flag.clone());
    }

    pub(super) fn owner(&self) -> Arc<RootInvocation> {
        self.owner.clone()
    }
}

impl Drop for Admission {
    fn drop(&mut self) {
        let mut gate = self.owner.gate.lock().expect("root admission poisoned");
        let retired = gate
            .live
            .remove(&self.key)
            .expect("root reservation already retired");
        if gate.closed && gate.live.is_empty() {
            self.owner.retired.notify_all();
        }
        drop(gate);
        drop(retired);
    }
}
