//! Bounded advisory lifecycle records for the ordinary CLI source watcher.
use std::num::NonZeroU64;

use crate::source::Diagnostic;
use serde_json::{json, Value};

const FORMAT: &str = "wang-source-watch/1";

/// A process-local source-watch attempt label, not a version or approval.
#[derive(Clone, Copy)]
pub struct SourceWatchAttempt {
    ordinal: NonZeroU64,
    batch: Option<u64>,
}

impl SourceWatchAttempt {
    pub fn first() -> Self {
        Self { ordinal: NonZeroU64::MIN, batch: None }
    }

    pub fn next(self) -> Option<Self> {
        self.ordinal.get().checked_add(1).and_then(NonZeroU64::new)
            .map(|ordinal| Self { ordinal, batch: None })
    }

    pub fn with_batch(self, ticket: u64) -> Self {
        Self { batch: Some(ticket), ..self }
    }

    pub fn waiting(ticket: u64) -> String {
        line(json!({"format": FORMAT, "status": "waiting", "batch": ticket.to_string()}))
    }

    pub fn queued(self) -> String {
        self.output(json!({
            "format": FORMAT, "status": "queued", "attempt": self.ordinal.get(),
        }))
    }

    fn output(self, mut row: Value) -> String {
        if let Some(batch) = self.batch { row["batch"] = json!(batch.to_string()); }
        line(row)
    }

    pub fn rejected_setup(self) -> String {
        self.rejected("check", "E_SOURCE_WATCH_SETUP", &[], None)
    }

    pub fn rejected_check(self, diagnostics: &[Diagnostic]) -> String {
        self.rejected("check", "E_SOURCE_WATCH_CHECK", diagnostics, None)
    }

    pub(super) fn rejected_activation(self, diagnostics: &[Diagnostic], generation: u64) -> String {
        self.rejected("activate", "E_SOURCE_WATCH_ACTIVATE", diagnostics, Some(generation))
    }

    pub(super) fn applied(self, generation: u64) -> String {
        self.output(json!({
            "format": FORMAT,
            "status": "applied",
            "attempt": self.ordinal.get(),
            "generation": generation,
        }))
    }

    fn rejected(
        self, stage: &'static str, fallback: &'static str, diagnostics: &[Diagnostic],
        generation: Option<u64>,
    ) -> String {
        // No file/path, raw diagnostic prose (which may contain paths), notes,
        // or source excerpts. At most one bounded compiler code is projected.
        let code = diagnostics.first().and_then(|d| d.code.as_deref()).filter(|code| {
            code.starts_with("E_") && code.len() <= 64
                && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        }).unwrap_or(fallback);
        let mut row = json!({
            "format": FORMAT,
            "status": "rejected",
            "stage": stage,
            "attempt": self.ordinal.get(),
            "code": code,
            "diagnostics": diagnostics.len(),
        });
        if let Some(generation) = generation {
            row["generation"] = json!(generation);
        }
        self.output(row)
    }
}

fn line(row: Value) -> String {
    let mut text = row.to_string();
    text.push('\n');
    text
}
