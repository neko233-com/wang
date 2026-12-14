//! Private native VM trial: ordinary handled jobs, resumable frames and timers.
//! A task handle observes the result; it never holds the invocation alive.
use crate::builtins::TaskCancellation;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

struct Member {
    flag: Arc<TaskCancellation>,
    // A frame can be dormant. Ordinary jobs and timers use their own wakeups.
    frame_id: Option<i64>,
}

#[derive(Default)]
struct Gate {
    closed: bool,
    #[cfg(test)]
    first_close: Option<Instant>,
    next: u64,
    // None is a reservation before the Task state exists. A close racing
    // registration still waits for the reservation and cancels it on bind.
    live: HashMap<u64, Option<Member>>,
}

#[derive(Default)]
pub(crate) struct RootInvocation {
    gate: Mutex<Gate>,
    retired: Condvar,
    request: bool,
}

/// Not cloneable: the reservation is a job, logical frame or timer's last guard.
/// Dropping a reservation before publication is also the rollback path.
pub(crate) struct Admission {
    owner: Arc<RootInvocation>,
    key: u64,
}

impl RootInvocation {
    pub(crate) fn request() -> Self {
        Self {
            request: true,
            ..Self::default()
        }
    }

    pub(crate) fn is_request(&self) -> bool {
        self.request
    }

    /// A successful callback must not wait for unrelated server tasks.
    /// Keep admission open for descendants until the last member returns;
    /// testing zero and sealing share the same lock as reserve().
    pub(crate) fn finish_request(&self) {
        debug_assert!(self.request);
        let mut gate = self.gate.lock().expect("root admission poisoned");
        while !gate.live.is_empty() {
            gate = self.retired.wait(gate).expect("request drain poisoned");
        }
        gate.closed = true;
    }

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
        let mut frames = Vec::new();
        {
            let mut gate = self.gate.lock().expect("root admission poisoned");
            #[cfg(test)]
            gate.first_close.get_or_insert(until);
            gate.closed = true;
            // Only atomic requests under this lock. Never acquire a task,
            // channel or scheduler lock, run destructors, or dispatch here.
            for member in gate.live.values().flatten() {
                member.flag.request_root_cancel();
                if let Some(id) = member.frame_id {
                    frames.push((id, member.flag.clone()));
                }
            }
        }
        // Dispatch outside the gate: cancelling a waiter can immediately
        // release its final reservation and publish other ready work.
        crate::builtins::wake_root_resumes(&frames);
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

    #[cfg(test)]
    pub(crate) fn close_deadline(&self) -> Option<Instant> {
        self.gate.lock().unwrap().first_close
    }

    pub(crate) fn is_quiet(&self) -> bool {
        let gate = self.gate.lock().expect("root admission poisoned");
        gate.closed && gate.live.is_empty()
    }
}

impl Admission {
    pub(crate) fn bind(&mut self, flag: &Arc<TaskCancellation>) {
        self.bind_member(flag, None);
    }

    pub(super) fn bind_frame(&mut self, id: i64, flag: &Arc<TaskCancellation>) {
        self.bind_member(flag, Some(id));
    }

    fn bind_member(&mut self, flag: &Arc<TaskCancellation>, frame_id: Option<i64>) {
        let mut gate = self.owner.gate.lock().expect("root admission poisoned");
        if gate.closed {
            // Not visible to a worker yet; there is no parked waiter to wake.
            flag.request_root_cancel();
        }
        let slot = gate.live.get_mut(&self.key).expect("lost root reservation");
        assert!(slot.is_none(), "reused root reservation");
        *slot = Some(Member {
            flag: flag.clone(),
            frame_id,
        });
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
        if (gate.closed || self.owner.request) && gate.live.is_empty() {
            self.owner.retired.notify_all();
        }
        drop(gate);
        drop(retired);
    }
}
