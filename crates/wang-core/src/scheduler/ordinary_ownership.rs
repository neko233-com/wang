//! Receipts for ordinary VM tasks and direct deadlines. No root is armed
//! in production; this neither waits/cancels nor covers every producer.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::builtins::TaskOutcome;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    // Only the private, fenced test entry can mint this authority today.
    #[cfg(test)]
    Entry,
    Worker(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    Ordinary,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    Deadline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dispatch {
    Offered,
    Queued,
    Running,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    DeadlineClaimed,
    Rejected,
}

struct Active {
    route: Route,
    dispatch: Dispatch,
    body_retired: bool,
    terminal: Option<TaskOutcome>,
}

#[derive(Default)]
struct State {
    reserved: usize,
    live: HashMap<i64, Active>,
    #[cfg(test)]
    events: Vec<Event>,
}

#[derive(Default)]
pub(crate) struct Ledger(Mutex<State>);

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Bound(i64, Origin, Option<i64>, Route),
    Queued(i64),
    Running(i64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    DeadlineClaimed(i64),
    Rejected(i64),
    BodyRetired(i64),
    Terminal(i64, TaskOutcome),
    Retired(i64),
}

#[cfg(test)]
impl State {
    fn record(&mut self, event: Event) {
        assert!(self.events.len() < 128, "bounded ordinary ownership evidence");
        self.events.push(event);
    }
}

impl State {
    fn retire_if_complete(&mut self, id: i64) {
        if self.live.get(&id).is_some_and(|row| row.body_retired && row.terminal.is_some()) {
            self.live.remove(&id);
            #[cfg(test)]
            self.record(Event::Retired(id));
        }
    }

    fn queued(&mut self, id: i64) {
        // The sender can observe success after the worker has already run.
        // Reconcile only an existing offer; this never recreates a receipt.
        if let Some(row) = self.live.get_mut(&id) {
            if row.dispatch == Dispatch::Offered {
                row.dispatch = Dispatch::Queued;
                #[cfg(test)]
                self.record(Event::Queued(id));
            }
        }
    }
}

impl Ledger {
    #[cfg(test)]
    pub(crate) fn test_entry() -> (Arc<Self>, Authority) {
        let ledger = Arc::new(Self::default());
        (ledger.clone(), Authority { ledger, origin: Origin::Entry })
    }

    #[cfg(test)]
    pub(crate) fn snapshot(&self) -> (usize, usize, Vec<Event>) {
        let state = self.0.lock().expect("ordinary ownership ledger");
        (state.reserved, state.live.len(), state.events.clone())
    }
}

/// Authority travels from a real ordinary Job, not from a scheduler clone,
/// observer handle, cancellation token or the structured parent field.
pub(crate) struct Authority {
    ledger: Arc<Ledger>,
    origin: Origin,
}

impl Authority {
    pub(crate) fn worker_id(&self) -> Option<i64> {
        match self.origin {
            #[cfg(test)]
            Origin::Entry => None,
            Origin::Worker(id) => Some(id),
        }
    }

    pub(crate) fn reserve(&self) -> Option<Reservation> {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        if let Some(id) = self.worker_id() {
            let row = state.live.get(&id)?;
            if row.route != Route::Ordinary || row.dispatch != Dispatch::Running
                || row.body_retired || row.terminal.is_some()
            {
                return None;
            }
        }
        state.reserved = state.reserved.checked_add(1)?;
        Some(Reservation {
            ledger: Some(self.ledger.clone()),
            origin: self.origin,
        })
    }
}

/// A reservation precedes creation of a Task slot. Dropping it before bind
/// rolls it back; after bind the worker and terminal sides are separate.
pub(crate) struct Reservation {
    ledger: Option<Arc<Ledger>>,
    origin: Origin,
}

impl Reservation {
    pub(crate) fn bind(
        mut self,
        id: i64,
        linked_parent: Option<i64>,
        route: Route,
    ) -> (BodyReceipt, TerminalReceipt) {
        if let Some(parent) = linked_parent {
            assert_eq!(self.origin, Origin::Worker(parent), "ordinary ownership cannot forge a parent");
        }
        let ledger = self.ledger.take().expect("unbound ordinary reservation");
        {
            let mut state = ledger.0.lock().expect("ordinary ownership ledger");
            state.reserved -= 1;
            let previous = state.live.insert(id, Active {
                route,
                dispatch: Dispatch::Offered,
                body_retired: false,
                terminal: None,
            });
            assert!(previous.is_none(), "ordinary Task identity may bind only once");
            #[cfg(test)]
            state.record(Event::Bound(id, self.origin, linked_parent, route));
        }
        (
            BodyReceipt { ledger: ledger.clone(), id },
            TerminalReceipt { ledger, id },
        )
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        if let Some(ledger) = self.ledger.take() {
            ledger.0.lock().expect("ordinary ownership ledger").reserved -= 1;
        }
    }
}

/// This observation is not another pending ticket.
pub(super) struct QueueObservation {
    ledger: Arc<Ledger>,
    id: i64,
}

impl QueueObservation {
    pub(super) fn accepted(self) {
        self.ledger.0.lock().expect("ordinary ownership ledger").queued(self.id);
    }
}

pub(crate) struct BodyReceipt {
    ledger: Arc<Ledger>,
    id: i64,
}

impl BodyReceipt {
    pub(super) fn observe_queue(&self) -> QueueObservation {
        QueueObservation { ledger: self.ledger.clone(), id: self.id }
    }

    pub(super) fn start(&self) -> Authority {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        // Actual receipt from the worker channel also proves enqueue success.
        state.queued(self.id);
        let row = state.live.get_mut(&self.id).expect("ordinary worker admission");
        assert_eq!(row.route, Route::Ordinary);
        assert_eq!(row.dispatch, Dispatch::Queued);
        row.dispatch = Dispatch::Running;
        #[cfg(test)]
        state.record(Event::Running(self.id));
        Authority { ledger: self.ledger.clone(), origin: Origin::Worker(self.id) }
    }

    // A real timer popped by the reactor proves registration even if the
    // producer has not yet observed register() returning successfully.
    // There is intentionally no Authority result for a reactor.
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn claim_deadline(&self) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        state.queued(self.id);
        let row = state.live.get_mut(&self.id).expect("deadline admission");
        assert_eq!(row.route, Route::Deadline);
        assert_eq!(row.dispatch, Dispatch::Queued);
        row.dispatch = Dispatch::DeadlineClaimed;
        #[cfg(test)]
        state.record(Event::DeadlineClaimed(self.id));
    }

    pub(super) fn reject_offer(&self) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("rejected ownership offer");
        assert_eq!(row.dispatch, Dispatch::Offered);
        row.dispatch = Dispatch::Rejected;
        #[cfg(test)]
        state.record(Event::Rejected(self.id));
    }
}

impl Drop for BodyReceipt {
    // Held past ordinary capture cleanup and FinishGuard, or the deadline
    // service's per-item active decrement (if it actually registered).
    fn drop(&mut self) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("ordinary body retirement");
        row.body_retired = true;
        #[cfg(test)]
        state.record(Event::BodyRetired(self.id));
        state.retire_if_complete(self.id);
    }
}

/// Stored in the real Task state until its existing immutable terminal
/// publication. The historical observer slot retains no owner afterward.
pub(crate) struct TerminalReceipt {
    ledger: Arc<Ledger>,
    id: i64,
}

impl TerminalReceipt {
    pub(crate) fn published(self, outcome: TaskOutcome) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("ordinary terminal retirement");
        assert!(row.terminal.replace(outcome).is_none(), "one ordinary terminal publication");
        #[cfg(test)]
        state.record(Event::Terminal(self.id, outcome));
        state.retire_if_complete(self.id);
    }
}
