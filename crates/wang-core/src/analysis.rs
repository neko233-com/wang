use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::profiler::ProfileEntry;

/// Snapshot of the interpreter state exposed by `wang analysis`.
#[derive(Clone, Debug, Default)]
pub struct AnalysisState {
    pub status: String,
    pub stack: Vec<String>,
    pub live_slots: usize,
    pub calls: u64,
    /// Actual invocations using a verified private scalar register program.
    pub register_calls: u64,
    /// Private register calls that copied scalar words directly to a leaf.
    pub direct_register_leaf_calls: u64,
    pub exit_code: Option<i64>,
    pub error: Option<String>,
    pub error_detail: Option<String>,
    pub elapsed_ms: f64,
    pub profile: Vec<ProfileEntry>,
    pub updated_ms: u128,
}

impl AnalysisState {
    fn touch(&mut self) {
        self.updated_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
    }
}

/// Thread-safe sink shared by the VM and an analysis server.
#[derive(Clone)]
pub struct AnalysisSink {
    state: Arc<Mutex<AnalysisState>>,
    calls: Arc<AtomicU64>,
    register_calls: Arc<AtomicU64>,
    direct_register_leaf_calls: Arc<AtomicU64>,
}

impl Default for AnalysisSink {
    fn default() -> Self {
        Self::new()
    }
}

impl AnalysisSink {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(AnalysisState {
                status: "starting".to_string(),
                ..AnalysisState::default()
            })),
            calls: Arc::new(AtomicU64::new(0)),
            register_calls: Arc::new(AtomicU64::new(0)),
            direct_register_leaf_calls: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn enter(&self, function: &str) {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let mut state = self.state.lock().expect("analysis state poisoned");
        state.stack.push(function.to_string());
        state.status = "running".to_string();
        state.touch();
    }

    pub(crate) fn register_call(&self) {
        self.register_calls.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn direct_register_leaf_call(&self) {
        self.direct_register_leaf_calls.fetch_add(1, Ordering::Relaxed);
    }

    pub fn exit(&self) {
        let mut state = self.state.lock().expect("analysis state poisoned");
        state.stack.pop();
        state.touch();
    }

    pub fn set_heap(&self, live_slots: usize) {
        let mut state = self.state.lock().expect("analysis state poisoned");
        state.live_slots = live_slots;
        state.touch();
    }

    pub fn finish(
        &self,
        status: &str,
        exit_code: Option<i64>,
        error: Option<String>,
        error_detail: Option<String>,
        elapsed_ms: f64,
        profile: Vec<ProfileEntry>,
    ) {
        let mut state = self.state.lock().expect("analysis state poisoned");
        state.status = status.to_string();
        state.stack.clear();
        state.live_slots = crate::value::heap_live_count();
        state.exit_code = exit_code;
        state.error = error;
        state.error_detail = error_detail;
        state.elapsed_ms = elapsed_ms;
        state.profile = profile;
        state.calls = self.calls.load(Ordering::Relaxed);
        state.register_calls = self.register_calls.load(Ordering::Relaxed);
        state.direct_register_leaf_calls = self.direct_register_leaf_calls.load(Ordering::Relaxed);
        state.touch();
    }

    pub fn snapshot(&self) -> AnalysisState {
        let mut state = self.state.lock().expect("analysis state poisoned").clone();
        state.calls = self.calls.load(Ordering::Relaxed);
        state.register_calls = self.register_calls.load(Ordering::Relaxed);
        state.direct_register_leaf_calls = self.direct_register_leaf_calls.load(Ordering::Relaxed);
        state
    }

    pub fn calls(&self) -> u64 {
        self.calls.load(Ordering::Relaxed)
    }
}
