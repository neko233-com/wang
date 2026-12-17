//! Receipts for ordinary VM tasks, resumed frames, and deadlines. Only the
//! explicit fresh CLI bridge and the private tests can mint root authority.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};

#[allow(dead_code)]
mod closing;
#[allow(unused_imports)]
pub(crate) use closing::{CloseScope, DrainStatus};

use crate::builtins::TaskOutcome;

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod channel;
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) mod receive;
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) use channel::ChannelDeliveryGuard;
#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) use channel::{BlockingChannelWait, ChannelWaitFence, ChannelWaitProbe};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    #[cfg(any(test, all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
    Entry,
    Worker(i64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    ResumeProducer(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    Ordinary,
    Resumed,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    Deadline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dispatch {
    Offered,
    Queued,
    Running,
    FrameAdmitted,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    JoinParked,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    LinkedParked(i64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    JoinReady,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    ReceiveArmed(u64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    ReceiveQueued(u64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    DeadlineClaimed,
    Rejected,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
use super::ordinary_join_observation::{JoinAttempt, JoinStats};

struct Active {
    route: Route,
    dispatch: Dispatch,
    body_retired: bool,
    terminal: Option<TaskOutcome>,
    handoff_tails: usize,
    wake: Option<closing::Wake>,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    frame_deadline_reserved: bool,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    stock_linked_offered: bool,
    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    linked_i32_offered: bool,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    join_observation: Option<Arc<JoinAttempt>>,
}

#[derive(Default)]
struct State {
    closing: bool,
    reserved: usize,
    live: HashMap<i64, Active>,
    #[cfg(test)]
    events: Vec<Event>,
    #[cfg(test)]
    handoff_probe: Option<HandoffFence>,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    fresh_main_join: bool,
    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    ordinary_join_opt_in: bool,
    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    channel_wait_probe: Option<ChannelWaitFence>,
}

#[derive(Default)]
pub(crate) struct Ledger(
    Mutex<State>,
    Condvar,
    // Task slots hold only Weak references to this signal, never the ledger.
    Arc<AtomicBool>,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    Option<Arc<JoinStats>>,
);

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Bound(i64, Origin, Option<i64>, Route),
    Queued(i64),
    Running(i64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    SleepWait(i64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    DeadlineClaimed(i64),
    Rejected(i64),
    FrameAdmitted(i64),
    FrameTurn(i64, Option<usize>),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    JoinParked(i64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    JoinPinReleased(i64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    JoinReady(i64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    JoinSuffix(i64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    ReceiveArmed(i64, u64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    ReceiveQueued(i64, u64),
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    ReceiveClaimed(i64, u64, receive::Claim),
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
    fn quiet(&self) -> bool {
        self.reserved == 0 && self.live.is_empty()
    }

    fn retire_if_complete(&mut self, id: i64) {
        if self.live.get(&id).is_some_and(|row| {
            row.body_retired && row.terminal.is_some() && row.handoff_tails == 0
        }) {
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
    #[cfg(any(test, all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
    fn new_entry(ledger: Self) -> (Arc<Self>, Authority) {
        let ledger = Arc::new(ledger);
        (ledger.clone(), Authority { ledger, origin: Origin::Entry })
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn fresh_cli_scope(
        global_free: bool, observation: Option<Arc<JoinStats>>,
    ) -> (CloseScope, Authority) {
        let mut ledger = Self::default();
        ledger.0.get_mut().expect("fresh ordinary ownership ledger").fresh_main_join = global_free;
        ledger.3 = observation;
        let (ledger, entry) = Self::new_entry(ledger);
        (CloseScope::new(ledger), entry)
    }

    #[cfg(test)]
    pub(crate) fn test_entry() -> (Arc<Self>, Authority) {
        Self::new_entry(Self::default())
    }

    #[cfg(test)]
    pub(crate) fn test_scope() -> (Arc<Self>, CloseScope, Authority) {
        let (ledger, entry) = Self::test_entry();
        (ledger.clone(), CloseScope::new(ledger), entry)
    }

    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn test_join_scope() -> (Arc<Self>, CloseScope, Authority) {
        let (ledger, scope, authority) = Self::test_scope();
        authority.enable_join_fixture();
        (ledger, scope, authority)
    }

    fn signal_if_quiet(&self, state: &State) {
        if state.closing && state.quiet() {
            self.1.notify_all();
        }
    }

    #[cfg(test)]
    pub(crate) fn snapshot(&self) -> (usize, usize, Vec<Event>) {
        let state = self.0.lock().expect("ordinary ownership ledger");
        (state.reserved, state.live.len(), state.events.clone())
    }

    #[cfg(test)]
    pub(crate) fn probe_next_handoff(&self) -> HandoffProbe {
        let mut state = self.0.lock().expect("ordinary ownership ledger");
        assert!(state.handoff_probe.is_none());
        let (arrived, waiting) = std::sync::mpsc::channel();
        let (release, proceed) = std::sync::mpsc::channel();
        state.handoff_probe = Some(HandoffFence { arrived, proceed });
        HandoffProbe { waiting, release }
    }
}

#[cfg(test)]
pub(crate) struct HandoffProbe {
    pub(crate) waiting: std::sync::mpsc::Receiver<i64>,
    pub(crate) release: std::sync::mpsc::Sender<()>,
}

#[cfg(test)]
struct HandoffFence {
    arrived: std::sync::mpsc::Sender<i64>,
    proceed: std::sync::mpsc::Receiver<()>,
}

/// Authority travels from a real ordinary Job, not from a scheduler clone,
/// observer handle, cancellation token or the structured parent field.
pub(crate) struct Authority {
    ledger: Arc<Ledger>,
    origin: Origin,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JoinAdmission {
    FreshMainOnly,
    #[cfg(test)]
    ExistingFixture,
}

impl Authority {
    pub(crate) fn worker_id(&self) -> Option<i64> {
        match self.origin {
            #[cfg(any(test, all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
            Origin::Entry => None,
            Origin::Worker(id) => Some(id),
            #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
            Origin::ResumeProducer(_) => unreachable!("a frame is not ordinary worker authority"),
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn owns_worker_scope_signal(&self, id: i64, cancel: &crate::builtins::TaskCancellation) -> bool {
        // Worker authority is minted only by BodyReceipt::start on an
        // actually running ordinary Job, and never by an entry or frame.
        self.origin == Origin::Worker(id) && cancel.uses_scope_signal(&self.ledger.2)
    }

    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn note_sleep_wait(&self, id: i64) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        assert_eq!(self.origin, Origin::Worker(id));
        assert!(state.live.get(&id).is_some_and(|row| {
            row.route == Route::Ordinary && row.dispatch == Dispatch::Running && !row.body_retired
        }));
        state.record(Event::SleepWait(id));
    }

    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn enable_join_fixture(&self) -> Arc<Ledger> {
        assert_eq!(self.origin, Origin::Entry);
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        assert!(!state.closing && state.quiet() && !state.ordinary_join_opt_in);
        state.ordinary_join_opt_in = true;
        self.ledger.clone()
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn is_fresh_global_free_entry(&self) -> bool {
        // Only the genuine fresh CLI can set this provenance bit. The
        // separate Join test opt-in and worker authority do not qualify.
        self.origin == Origin::Entry
            && self.ledger.0.lock().expect("ordinary ownership ledger").fresh_main_join
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn join_offer(&self, direct_main: bool) -> Option<JoinAdmission> {
        if self.origin != Origin::Entry {
            return None;
        }
        let state = self.ledger.0.lock().expect("ordinary ownership ledger");
        if state.closing {
            return None;
        }
        if direct_main && state.fresh_main_join {
            return Some(JoinAdmission::FreshMainOnly);
        }
        #[cfg(test)]
        if state.ordinary_join_opt_in {
            return Some(JoinAdmission::ExistingFixture);
        }
        None
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn admits_fresh_join_target(&self, target: i64) -> bool {
        if !matches!(self.origin, Origin::Worker(_)) {
            return false;
        }
        let state = self.ledger.0.lock().expect("ordinary ownership ledger");
        state.fresh_main_join && !state.closing && state.live.get(&target).is_some_and(|row| {
            row.route == Route::Ordinary && row.terminal.is_none() && !row.body_retired
                && matches!(row.dispatch, Dispatch::Offered | Dispatch::Queued | Dispatch::Running)
        })
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn fresh_join_observation(&self) -> Option<Arc<JoinAttempt>> {
        self.ledger.3.as_ref().map(|stats| stats.attempt())
    }

    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn observe_fresh_join_fixture(&self) -> Arc<Ledger> {
        assert_eq!(self.origin, Origin::Entry);
        let state = self.ledger.0.lock().expect("ordinary ownership ledger");
        assert!(state.fresh_main_join && !state.ordinary_join_opt_in && !state.closing && state.quiet());
        self.ledger.clone()
    }

    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn reserve_linked_i32(&self, id: i64, flag: &crate::builtins::TaskCancellation)
        -> Option<LinkedI32Reservation>
    {
        if !self.owns_worker_scope_signal(id, flag) || flag.is_cancelled() {
            return None;
        }
        let mut state = self.ledger.0.lock().ok()?;
        if state.closing { return None; }
        let next = state.reserved.checked_add(1)?;
        let row = state.live.get_mut(&id)?;
        if row.route != Route::Ordinary || row.dispatch != Dispatch::Running
            || row.body_retired || row.terminal.is_some() || row.linked_i32_offered
        {
            return None;
        }
        row.linked_i32_offered = true; // Never clear on failure or after resume.
        state.reserved = next;
        Some(LinkedI32Reservation {
            parent: id,
            reserved: Reservation { ledger: Some(self.ledger.clone()), origin: self.origin },
        })
    }

    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn fixture_linked_ledger(&self) -> Arc<Ledger> {
        assert_eq!(self.origin, Origin::Entry);
        self.ledger.clone()
    }

    pub(crate) fn reserve(&self) -> Option<Reservation> {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        if state.closing {
            return None;
        }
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

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) struct LinkedI32Reservation {
    parent: i64,
    reserved: Reservation,
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl LinkedI32Reservation {
    pub(crate) fn take(self) -> (i64, Reservation) {
        (self.parent, self.reserved)
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) struct StockLinkedReservation { parent: i64, unbound: Reservation }

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl StockLinkedReservation {
    pub(crate) fn parent(&self) -> i64 { self.parent }
    pub(crate) fn close_signal(&self) -> Weak<AtomicBool> { self.unbound.close_signal() }
    pub(crate) fn bind(self, child: i64) -> Option<(BodyReceipt, TerminalReceipt)> {
        let Self { parent, mut unbound } = self;
        if child <= 0 || child == parent || unbound.origin != Origin::Worker(parent) { return None; }
        let ledger = unbound.ledger.as_ref()?.clone();
        let mut state = ledger.0.lock().ok()?;
        if state.closing || state.live.contains_key(&child) || !state.live.get(&parent).is_some_and(|p|
            p.route == Route::Ordinary && p.dispatch == Dispatch::Running
                && p.terminal.is_none() && !p.body_retired && p.stock_linked_offered) { return None; }
        let reserved = state.reserved.checked_sub(1)?;
        state.live.try_reserve(1).ok()?;
        #[cfg(test)]
        {
            if state.events.len() > 112 { return None; }
            state.events.try_reserve(16).ok()?;
        }
        let body = BodyReceipt { ledger: ledger.clone(), id: child };
        let terminal = TerminalReceipt { ledger: ledger.clone(), id: child };
        state.live.insert(child, Active {
            route: Route::Ordinary, dispatch: Dispatch::Offered, body_retired: false, terminal: None,
            handoff_tails: 0, wake: None, frame_deadline_reserved: false, stock_linked_offered: false,
            #[cfg(test)]
            linked_i32_offered: false,
            join_observation: None,
        });
        state.reserved = reserved;
        unbound.ledger = None;
        #[cfg(test)]
        state.events.push(Event::Bound(child, Origin::Worker(parent), Some(parent), Route::Ordinary));
        Some((body, terminal))
    }
}

/// A reservation precedes creation of a Task slot. Dropping it before bind
/// rolls it back; after bind the worker and terminal sides are separate.
pub(crate) struct Reservation {
    ledger: Option<Arc<Ledger>>,
    origin: Origin,
}

impl Reservation {
    pub(crate) fn close_signal(&self) -> Weak<AtomicBool> {
        Arc::downgrade(&self.ledger.as_ref().expect("live reservation").2)
    }

    pub(crate) fn bind(
        mut self,
        id: i64,
        linked_parent: Option<i64>,
        route: Route,
    ) -> (BodyReceipt, TerminalReceipt) {
        match self.origin {
            #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
            Origin::ResumeProducer(parent) => {
                assert_eq!(route, Route::Deadline);
                assert_eq!(linked_parent, Some(parent), "a frame deadline must keep its actual parent");
            }
            Origin::Worker(parent) => {
                if route != Route::Ordinary || linked_parent.is_some() {
                    assert_eq!(linked_parent, Some(parent), "ownership must keep the actual worker link");
                }
            }
            #[cfg(any(test, all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
            Origin::Entry => assert!(linked_parent.is_none(), "root entry is not a linked worker"),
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
                handoff_tails: 0,
                wake: None,
                #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
                frame_deadline_reserved: false,
                #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
                stock_linked_offered: false,
                #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
                linked_i32_offered: false,
                #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
                join_observation: None,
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
            let mut state = ledger.0.lock().expect("ordinary ownership ledger");
            state.reserved -= 1;
            ledger.signal_if_quiet(&state);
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

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn deadline_accepted(self, service: &Arc<super::TimerQueue>) {
        let late = {
            let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
            state.queued(self.id);
            if let Some(row) = state.live.get_mut(&self.id) {
                assert_eq!(row.route, Route::Deadline);
                row.wake = Some(closing::Wake::Deadline(Arc::downgrade(service)));
                state.closing
            } else {
                false // Already terminal and physically retired.
            }
        };
        // A successful link racing the closing snapshot was not in that
        // snapshot. Pulse this same already-registered service after the gate.
        if late {
            service.cancellation_changed();
        }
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

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn reserve_stock_linked(&self, owner: &Authority, flag: &crate::builtins::TaskCancellation)
        -> Option<StockLinkedReservation>
    {
        if !Arc::ptr_eq(&self.ledger, &owner.ledger) || !owner.owns_worker_scope_signal(self.id, flag)
            || flag.is_cancelled() { return None; }
        let mut state = self.ledger.0.lock().ok()?;
        if state.closing { return None; }
        let reserved = state.reserved.checked_add(1)?;
        let row = state.live.get_mut(&self.id)?;
        if row.route != Route::Ordinary || row.dispatch != Dispatch::Running || row.body_retired
            || row.terminal.is_some() || row.stock_linked_offered { return None; }
        row.stock_linked_offered = true;
        state.reserved = reserved;
        Some(StockLinkedReservation { parent: self.id,
            unbound: Reservation { ledger: Some(self.ledger.clone()), origin: owner.origin } })
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn park_stock_linked(&self, child: &BodyReceipt) -> bool {
        if !Arc::ptr_eq(&self.ledger, &child.ledger) || child.id == self.id { return false; }
        let Ok(mut state) = self.ledger.0.lock() else { return false; };
        if state.closing || !state.live.get(&child.id).is_some_and(|row|
            row.route == Route::Ordinary && row.dispatch == Dispatch::Offered
                && !row.body_retired && row.terminal.is_none()) { return false; }
        let Some(row) = state.live.get_mut(&self.id) else { return false; };
        if row.route != Route::Ordinary || row.dispatch != Dispatch::Running || !row.stock_linked_offered
            || row.body_retired || row.terminal.is_some() { return false; }
        row.dispatch = Dispatch::LinkedParked(child.id);
        true
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn resume_stock_linked(&self, child: i64) -> bool {
        let Ok(mut state) = self.ledger.0.lock() else { return false; };
        if state.closing || state.live.contains_key(&child) { return false; }
        let Some(row) = state.live.get_mut(&self.id) else { return false; };
        if row.dispatch != Dispatch::LinkedParked(child) || row.body_retired || row.terminal.is_some() {
            return false;
        }
        row.dispatch = Dispatch::Running;
        true
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn reject_stock_linked_if_offered(&self) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("linked body still held");
        if row.dispatch == Dispatch::Offered {
            row.dispatch = Dispatch::Rejected;
            #[cfg(test)]
            state.record(Event::Rejected(self.id));
        }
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

    pub(super) fn admit_frame(&self) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("frame admission");
        assert_eq!((row.route, row.dispatch), (Route::Resumed, Dispatch::Offered));
        row.dispatch = Dispatch::FrameAdmitted;
        #[cfg(test)]
        state.record(Event::FrameAdmitted(self.id));
    }

    #[cfg(test)]
    pub(super) fn observe_frame_turn(&self, step: Option<usize>) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get(&self.id).expect("executing frame");
        assert_eq!(row.dispatch, Dispatch::FrameAdmitted);
        state.record(Event::FrameTurn(self.id, step));
    }

    // The caller has already moved the real frame out of its registration
    // and released the registration/index locks. A stale loser has no frame.
    pub(super) fn acquire_frame_handoff(&self, winning_callback: bool) -> FrameHandoffTail {
        #[cfg(not(test))]
        let _ = winning_callback;
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("frame handoff");
        assert_eq!((row.route, row.dispatch), (Route::Resumed, Dispatch::FrameAdmitted));
        row.handoff_tails = row.handoff_tails.checked_add(1).expect("handoff tail bound");
        FrameHandoffTail {
            ledger: self.ledger.clone(),
            id: self.id,
            #[cfg(test)]
            fence: if winning_callback { state.handoff_probe.take() } else { None },
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn park_join(&self, observation: Option<Arc<JoinAttempt>>) -> FrameHandoffTail {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("ordinary Join body");
        assert_eq!((row.route, row.dispatch), (Route::Ordinary, Dispatch::Running));
        row.dispatch = Dispatch::JoinParked;
        row.join_observation = observation;
        row.handoff_tails = row.handoff_tails.checked_add(1).expect("handoff tail bound");
        #[cfg(test)]
        state.record(Event::JoinParked(self.id));
        FrameHandoffTail {
            ledger: self.ledger.clone(), id: self.id,
            #[cfg(test)]
            fence: None,
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn acquire_join_handoff(&self) -> FrameHandoffTail {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("ordinary Join handoff");
        assert_eq!((row.route, row.dispatch), (Route::Ordinary, Dispatch::JoinParked));
        row.handoff_tails = row.handoff_tails.checked_add(1).expect("handoff tail bound");
        FrameHandoffTail {
            ledger: self.ledger.clone(), id: self.id,
            #[cfg(test)]
            fence: state.handoff_probe.take(),
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn ready_join(&self) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("ordinary Join delivery");
        assert_eq!((row.route, row.dispatch), (Route::Ordinary, Dispatch::JoinParked));
        row.dispatch = Dispatch::JoinReady;
        row.wake = None;
        #[cfg(test)]
        state.record(Event::JoinReady(self.id));
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn run_join_suffix(&self) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("ordinary Join suffix");
        assert_eq!((row.route, row.dispatch), (Route::Ordinary, Dispatch::JoinReady));
        row.dispatch = Dispatch::Running;
        #[cfg(test)]
        state.record(Event::JoinSuffix(self.id));
    }

    // Only the genuine executed deadline-start arm asks for this child
    // reservation. The frame grants no generic VM or reactor authority.
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn reserve_frame_deadline(&self) -> Option<Reservation> {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        if state.closing {
            return None;
        }
        let reserved = state.reserved.checked_add(1)?;
        let row = state.live.get_mut(&self.id)?;
        if (row.route, row.dispatch) != (Route::Resumed, Dispatch::FrameAdmitted)
            || row.body_retired || row.terminal.is_some() || row.frame_deadline_reserved
        {
            return None;
        }
        row.frame_deadline_reserved = true;
        state.reserved = reserved;
        Some(Reservation {
            ledger: Some(self.ledger.clone()),
            origin: Origin::ResumeProducer(self.id),
        })
    }

    pub(crate) fn reject_offer(&self) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("rejected ownership offer");
        assert_eq!(row.dispatch, Dispatch::Offered);
        row.dispatch = Dispatch::Rejected;
        #[cfg(test)]
        state.record(Event::Rejected(self.id));
    }
}

impl Drop for BodyReceipt {
    // Held past ordinary/frame capture cleanup and FinishGuard, or the
    // deadline service's per-item active decrement when it did register.
    fn drop(&mut self) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("ordinary body retirement");
        row.body_retired = true;
        #[cfg(test)]
        state.record(Event::BodyRetired(self.id));
        state.retire_if_complete(self.id);
        self.ledger.signal_if_quiet(&state);
    }
}

/// Counts only a winning registration callback after moving the frame
/// out. It carries no frame, scheduler, cancellation, or target authority.
pub(crate) struct FrameHandoffTail {
    ledger: Arc<Ledger>,
    id: i64,
    #[cfg(test)]
    fence: Option<HandoffFence>,
}

impl FrameHandoffTail {
    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn note_join_pin_released(&self) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get(&self.id).expect("releasing an actual parked Join pin");
        assert_eq!((row.route, row.dispatch), (Route::Ordinary, Dispatch::JoinParked));
        assert!(row.handoff_tails > 0);
        state.record(Event::JoinPinReleased(self.id));
    }

    pub(crate) fn publish_dormant(&self, registration: &Arc<crate::builtins::ResumeRegistration>) {
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("registering frame");
        match (row.route, row.dispatch) {
            (Route::Resumed, Dispatch::FrameAdmitted) => {}
            #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
            (Route::Ordinary, Dispatch::JoinParked) => {}
            _ => unreachable!("only actual parked frames publish locators"),
        }
        // The registrar's own tail keeps this row live even if close wins
        // before the waiter link is installed. The caller rechecks the shared
        // signal under the real target/dormant gates before it can park.
        row.wake = Some(closing::Wake::Frame(Arc::downgrade(registration)));
    }
}

impl Drop for FrameHandoffTail {
    fn drop(&mut self) {
        #[cfg(test)]
        if let Some(fence) = self.fence.take() {
            if fence.arrived.send(self.id).is_ok() {
                let _ = fence.proceed.recv_timeout(std::time::Duration::from_secs(10));
            }
        }
        let mut state = self.ledger.0.lock().expect("ordinary ownership ledger");
        let row = state.live.get_mut(&self.id).expect("frame handoff retirement");
        row.handoff_tails = row.handoff_tails.checked_sub(1).expect("one receipt per real frame access");
        state.retire_if_complete(self.id);
        self.ledger.signal_if_quiet(&state);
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
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if outcome == TaskOutcome::Completed {
            if let Some(observation) = &row.join_observation {
                observation.completed_terminal();
            }
        }
        #[cfg(test)]
        state.record(Event::Terminal(self.id, outcome));
        state.retire_if_complete(self.id);
        self.ledger.signal_if_quiet(&state);
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[test]
fn fresh_main_join_authority_requires_same_live_ordinary_ledger_target() {
    // Pure admission/ledger oracle, separate from the real scheduler witness.
    let (_close, fresh) = Ledger::fresh_cli_scope(true, None);
    let (_foreign_ledger, foreign) = Ledger::test_entry();
    let (_globals_close, globals) = Ledger::fresh_cli_scope(false, None);
    assert_eq!(fresh.join_offer(true), Some(JoinAdmission::FreshMainOnly));
    assert_eq!(fresh.join_offer(false), None);
    assert_eq!(foreign.join_offer(true), None);
    assert_eq!(globals.join_offer(true), None);

    let (caller_body, caller_terminal) = fresh.reserve().unwrap().bind(1, None, Route::Ordinary);
    let worker = caller_body.start();
    let (target_body, target_terminal) = fresh.reserve().unwrap().bind(2, None, Route::Ordinary);
    let (other_body, other_terminal) = foreign.reserve().unwrap().bind(3, None, Route::Ordinary);
    let (deadline_body, deadline_terminal) = fresh.reserve().unwrap().bind(4, None, Route::Deadline);

    assert_eq!(worker.join_offer(true), None);
    assert!(!fresh.admits_fresh_join_target(2));
    assert!(worker.admits_fresh_join_target(2));
    assert!(!worker.admits_fresh_join_target(3));
    assert!(!worker.admits_fresh_join_target(4));
    target_terminal.published(TaskOutcome::Completed);
    assert!(!worker.admits_fresh_join_target(2));
    drop((caller_body, target_body, other_body, deadline_body));
    caller_terminal.published(TaskOutcome::Completed);
    other_terminal.published(TaskOutcome::Completed);
    deadline_terminal.published(TaskOutcome::Completed);
}
