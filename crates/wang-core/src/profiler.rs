use std::collections::HashMap;
use std::time::{Duration, Instant};

/// One profiled function: call count and inclusive wall time.
#[derive(Clone, Debug)]
pub struct ProfileEntry {
    pub name: String,
    pub calls: u64,
    pub total: Duration,
}

/// Lightweight instrumented profiler for the interpreter.
///
/// It records inclusive time at every `Vm::invoke`, so recursive calls are
/// counted per invocation. It is deliberately allocation-light on the hot path:
/// only one hash lookup per call and one `Duration` sample.
#[derive(Debug)]
pub struct Profiler {
    started: Instant,
    entries: HashMap<String, ProfileEntry>,
    samples: u64,
}

impl Default for Profiler {
    fn default() -> Self {
        Self::new()
    }
}

impl Profiler {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            entries: HashMap::new(),
            samples: 0,
        }
    }

    pub fn record(&mut self, name: &str, elapsed: Duration) {
        self.samples += 1;
        let entry = self.entries.entry(name.to_string()).or_insert_with(|| ProfileEntry {
            name: name.to_string(),
            calls: 0,
            total: Duration::ZERO,
        });
        entry.calls += 1;
        entry.total += elapsed;
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    pub fn samples(&self) -> u64 {
        self.samples
    }

    /// Entries sorted by inclusive time, longest first, then by call count.
    pub fn report(&self) -> Vec<ProfileEntry> {
        let mut entries: Vec<_> = self.entries.values().cloned().collect();
        entries.sort_by(|a, b| {
            b.total
                .cmp(&a.total)
                .then_with(|| b.calls.cmp(&a.calls))
                .then_with(|| a.name.cmp(&b.name))
        });
        entries
    }
}
