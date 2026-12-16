//! Exact test-only ownership sample immediately before task terminal publication.
//! Reads weak counts only; it neither calls back nor takes a second runtime lock.
use super::{task_record, TaskCancellation, TaskOutcome};
use crate::checker::CheckedProject;
use crate::profiler::SharedProfilerState;
use crate::scheduler::Scheduler;
use crate::value::Shared;
use std::sync::{Arc, Mutex, OnceLock, Weak};

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Snapshot {
    pub(crate) outcome: TaskOutcome,
    pub(crate) project: usize,
    pub(crate) profile: usize,
    pub(crate) argument: usize,
    pub(crate) cancellation: usize,
    pub(crate) scheduler: usize,
}

pub(crate) struct Probe {
    pub(crate) project: Weak<CheckedProject>,
    pub(crate) profile: Weak<SharedProfilerState>,
    pub(crate) argument: Weak<Mutex<Shared>>,
    pub(crate) cancellation: Weak<TaskCancellation>,
    pub(crate) scheduler: Weak<Scheduler>,
    pub(crate) at_publication: Arc<OnceLock<Snapshot>>,
}

impl Probe {
    pub(super) fn observe(self, outcome: TaskOutcome) {
        self.at_publication.set(Snapshot {
            outcome,
            project: self.project.strong_count(),
            profile: self.profile.strong_count(),
            argument: self.argument.strong_count(),
            cancellation: self.cancellation.strong_count(),
            scheduler: self.scheduler.strong_count(),
        }).expect("one publication observation");
    }
}

pub(crate) fn arm(id: i64, probe: Probe) {
    let slot = task_record(id).expect("existing offered task");
    let mut state = slot.state.lock().expect("offered task state");
    assert!(state.terminal.is_none() && !state.body_finished);
    assert!(state.rejected_payload_probe.replace(probe).is_none());
}
