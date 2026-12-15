//! Optional fresh-root counters, not scheduler or task ownership.
use std::io::{self, Write};
use std::sync::{
    atomic::{AtomicU8, AtomicUsize, Ordering},
    Arc,
};

const LINKED: u8 = 1 << 0;
const DISPATCH_RETURNED: u8 = 1 << 1;
const SUFFIX_OK: u8 = 1 << 2;
const TERMINAL: u8 = 1 << 3;
const COMPLETE: u8 = LINKED | DISPATCH_RETURNED | SUFFIX_OK | TERMINAL;

#[derive(Default)]
pub(crate) struct JoinStats {
    linked: AtomicUsize,
    dispatch_returned: AtomicUsize,
    suffix_terminal: AtomicUsize,
    complete: AtomicUsize,
}

impl JoinStats {
    pub(super) fn attempt(self: &Arc<Self>) -> Arc<JoinAttempt> {
        Arc::new(JoinAttempt { stats: self.clone(), flags: AtomicU8::new(0) })
    }

    pub(crate) fn write_summary(&self) {
        // Published by the root after its normal wait, never under a VM,
        // ledger, scheduler, or task lock. Diagnostic I/O cannot change rc.
        let value = |counter: &AtomicUsize| counter.load(Ordering::SeqCst);
        let _ = writeln!(
            io::stderr().lock(),
            "[wang] ordinary-join/1 linked={} dispatch_returned={} suffix_terminal={} complete={}",
            value(&self.linked),
            value(&self.dispatch_returned),
            value(&self.suffix_terminal),
            value(&self.complete),
        );
    }
}

/// Correlates events on a single real waiter, not totals from different jobs.
/// It contains no Task, frame, scheduler, wake, cancellation or ledger owner.
pub(crate) struct JoinAttempt {
    stats: Arc<JoinStats>,
    flags: AtomicU8,
}

impl JoinAttempt {
    fn record(&self, flag: u8) {
        let previous = self.flags.fetch_or(flag, Ordering::SeqCst);
        if previous != COMPLETE && (previous | flag) == COMPLETE {
            self.stats.complete.fetch_add(1, Ordering::SeqCst);
        }
    }

    pub(crate) fn linked(&self) {
        self.stats.linked.fetch_add(1, Ordering::SeqCst);
        self.record(LINKED);
    }

    pub(super) fn dispatch_returned(&self) {
        if self.flags.load(Ordering::SeqCst) & LINKED != 0 {
            self.stats.dispatch_returned.fetch_add(1, Ordering::SeqCst);
            self.record(DISPATCH_RETURNED);
        }
    }

    pub(super) fn suffix_succeeded(&self) {
        self.record(SUFFIX_OK);
    }

    pub(super) fn completed_terminal(&self) {
        let necessary = LINKED | SUFFIX_OK;
        if self.flags.load(Ordering::SeqCst) & necessary == necessary {
            self.stats.suffix_terminal.fetch_add(1, Ordering::SeqCst);
            self.record(TERMINAL);
        }
    }
}
