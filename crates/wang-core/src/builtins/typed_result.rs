use super::*;
use crate::ir::TypedResultShape;
use std::time::{Duration, Instant};
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

pub(crate) mod join_all;

/// Wang's worker ID distinguishes worker roles, but every untagged
/// Rust thread starts with ID 1. The checked grant additionally binds
/// a real thread identity, private to this one execution.
#[derive(Clone, Copy)]
pub(crate) struct RootThread(std::thread::ThreadId);

impl RootThread {
    pub(crate) fn capture() -> Option<Self> {
        has_root_role().then(|| Self(std::thread::current().id()))
    }

    pub(crate) fn is_current(self) -> bool {
        has_root_role() && self.0 == std::thread::current().id()
    }
}

pub(crate) fn has_root_role() -> bool { thread_id() == 1 }

pub(crate) struct Observer {
    id: i64,
    slot: Arc<TaskSlot>,
    owner: RootThread,
    retirement: Option<Arc<Retirement>>,
    width: ResultWidth,
    record: Option<StockRecordTag>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResultWidth { I32, I64, Record }

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StockRecordTag {
    pub(crate) key: Arc<str>,
    pub(crate) fields: u8,
}

impl StockRecordTag {
    fn canonical(&self, bits: &[u32; 4]) -> bool {
        (1..=4).contains(&self.fields) && bits[self.fields as usize..].iter().all(|word| *word == 0)
    }
}

impl ResultWidth {
    fn signed_shape(self) -> Option<TypedResultShape> {
        match self {
            Self::I32 => Some(TypedResultShape::I32),
            Self::I64 => Some(TypedResultShape::I64),
            Self::Record => None,
        }
    }

    fn accept(self, value: &TaskValue) -> bool {
        matches!((self, value),
            (Self::I32, TaskValue::I32(_)) | (Self::I64, TaskValue::I64(_)) | (Self::Record, TaskValue::Record(_, _)))
    }
    pub(crate) fn result(self, n: i64) -> Option<TaskValue> {
        match self {
            Self::I32 => Some(TaskValue::I32(i32::try_from(n).ok()?)),
            Self::I64 => Some(TaskValue::I64(n)),
            Self::Record => None,
        }
    }
}

// The outer error is not an authored result: timeouts, cancellation,
// ownership violations and incoherent packets can never be recovered as
// values. Successful ordinary observation keeps the legacy API.
enum RetiredTerminal {
    Value(TaskValue),
    Rejected(crate::ir::AuthoredLeafRejection),
    Cancelled(WorkerExit),
}

// Job evidence is captured before sampling the legacy cancellation flag.
// In particular a failed/panicked body is not a cooperative stop merely
// because the terminal bit subsequently becomes Cancelled.
#[derive(Clone, Copy)]
pub(crate) enum WorkerExit { ValidReturn, AtCancellationGate, HardFailure }

type TypedPacket = Result<RetiredTerminal, &'static str>;

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum RetiredInt32 {
    Value(i32),
    Rejected(crate::ir::AuthoredLeafRejection),
}

fn legacy_packet(packet: TypedPacket) -> Result<TaskValue, &'static str> {
    match packet? {
        RetiredTerminal::Value(value) => Ok(value),
        RetiredTerminal::Rejected(_) => Err("E_TYPED_TASK_FAILED"),
        RetiredTerminal::Cancelled(_) => Err("E_TYPED_TASK_CANCELLED"),
    }
}

// Build a new canonical checked inline value, never reinterpret the
// worker packet as a Result tag or trust unpacked caller bits.
fn join_result_value(expected: TypedResultShape, packet: RetiredTerminal)
    -> Result<crate::value::InlineSumValue, &'static str>
{
    use crate::types::InlineVariant;
    let (tag, payload) = match (expected, packet) {
        (TypedResultShape::I32, RetiredTerminal::Value(TaskValue::I32(bits))) =>
            (InlineVariant::Ok, Value::Int(i64::from(bits))),
        (TypedResultShape::I64, RetiredTerminal::Value(TaskValue::I64(bits))) =>
            (InlineVariant::Ok, Value::Int(bits)),
        (_, RetiredTerminal::Rejected(proof)) if proof.result_shape() == expected =>
            (InlineVariant::Err, Value::Int(1)),
        (_, RetiredTerminal::Cancelled(_)) => return Err("E_TYPED_TASK_CANCELLED"),
        _ => return Err("E_TYPED_TASK_STATE"),
    };
    crate::value::InlineSumValue::new(expected.layout(), tag, Some(&payload))
        .ok_or("E_TYPED_TASK_STATE")
}

fn narrow(packet: TypedPacket) -> Result<i32, &'static str> {
    match legacy_packet(packet)? {
        TaskValue::I32(value) => Ok(value),
        _ => Err("E_TYPED_TASK_STATE"),
    }
}

fn scope_open(slot: &TaskSlot) -> bool {
    slot.scope_close.as_ref().and_then(std::sync::Weak::upgrade)
        .is_some_and(|closed| !closed.load(Ordering::SeqCst))
}

#[cfg(test)]
thread_local! {
    static RETIRED_AUTHORED_REJECTIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn take_fixture_rejections() -> usize {
    RETIRED_AUTHORED_REJECTIONS.with(|count| count.replace(0))
}

#[derive(Default)]
struct RetirementState {
    packet: Option<TypedPacket>,
    waker: Option<Waker>,
}

#[derive(Default)]
struct Retirement {
    state: Mutex<RetirementState>,
    ready: Condvar,
}

/// Unique to the normal typed worker offer. The result is recovered from
/// the original slot, which no longer has a usable numeric index.
pub(crate) struct RetirementProducer {
    slot: Arc<TaskSlot>,
    retirement: Arc<Retirement>,
    width: ResultWidth,
    record: Option<StockRecordTag>,
    group: Option<join_all::Watch>,
}

impl RetirementProducer {
    pub(crate) fn signed_shape(&self) -> Option<TypedResultShape> { self.width.signed_shape() }
    // Called after the actual accepted worker counters and body retire.
    pub(crate) fn complete(&self, id: i64, n: i64) -> bool {

        let Some(value) = self.width.result(n) else { return false; };
        self.complete_packet(id, value)
    }

    pub(crate) fn complete_record(&self, id: i64, bits: [u32; 4]) -> bool {
        let Some(tag) = &self.record else { return false; };
        if !tag.canonical(&bits) { return false; }
        self.complete_packet(id, TaskValue::Record(tag.clone(), bits))
    }

    fn complete_packet(&self, id: i64, value: TaskValue) -> bool {
        if !self.width.accept(&value)
            || !task_record(id).is_some_and(|slot| Arc::ptr_eq(&slot, &self.slot))
        { return false; }
        task_finish_value(id, value);
        true
    }

    /// Freeze eligibility in the exact TaskSlot terminal transaction, not
    /// at the earlier legacy failure mark or at later worker retirement.
    pub(crate) fn confirm_uncancelled_failed_publication(&self, id: i64) -> bool {
        let Some(slot) = task_record(id) else { return false; };
        if !slot.producer_only || !Arc::ptr_eq(&slot, &self.slot) { return false; }
        let mut confirmed = false;
        task_finish_slot(Some(id), Some(slot), None, |cancelled, state| {
            // This producer has no caller token or ancestry. Explicit
            // cancellation holds this same slot gate; only owned-scope
            // close is lockless here. The SeqCst open sample below is the
            // typed publication linearization point with that scope close.
            // Never mutate the legacy Failed-over-Cancelled ordering.
            confirmed = !cancelled && state.outcome == TaskOutcome::Failed && scope_open(&self.slot);
        });
        confirmed
    }

    pub(crate) fn after_worker_retired(
        self, rejection: Option<crate::ir::AuthoredLeafRejection>, exit: WorkerExit,
    ) {
        let packet = self.slot.state.lock().map_err(|_| "E_TYPED_TASK_STATE")
            .and_then(|state| match (state.terminal, state.return_value.as_ref()) {
                (Some(TaskOutcome::Completed), Some(value)) if self.width.accept(value)
                    && match value { TaskValue::Record(tag, bits) => self.record.as_ref() == Some(tag) && tag.canonical(bits), _ => true }
                    => Ok(RetiredTerminal::Value(value.clone())),
                (Some(TaskOutcome::Failed), None) => match rejection {
                    Some(proof) if self.signed_shape() == Some(proof.result_shape()) => Ok(RetiredTerminal::Rejected(proof)),
                    _ => Err("E_TYPED_TASK_FAILED"),
                },
                (Some(TaskOutcome::Cancelled), None) => Ok(RetiredTerminal::Cancelled(exit)),
                _ => Err("E_TYPED_TASK_STATE"),
            });
        let notice = self.group.as_ref().map(|_| join_all::Notice::of(&packet));
        let waker = {
            let mut state = self.retirement.state.lock().expect("typed retirement");
            state.packet = Some(packet);
            state.waker.take()
        };
        if let (Some(group), Some(notice)) = (self.group, notice) {
            // Publish outside the slot and packet gates. Only a physically
            // retired, already installed exact packet can wake this owner.
            group.publish(notice);
        }
        self.retirement.ready.notify_one();
        if let Some(waker) = waker {
            // Scheduling consumes a wake outside task, ledger and packet
            // gates. A callback panic cannot alter or replay the result.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| waker.wake()));
        }
    }
}

/// Private stock linked worker terminal, never a JoinResult or a Wang handle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StockLinkedExit { Word(i32), Cancelled, Hard }

impl StockLinkedExit {
    fn parts(self) -> (Option<TaskValue>, TaskBodyExit) {
        match self {
            Self::Word(word) => (Some(TaskValue::I32(word)), TaskBodyExit::Completed),
            Self::Cancelled => (None, TaskBodyExit::Completed),
            Self::Hard => (None, TaskBodyExit::Refused),
        }
    }
}

pub(crate) struct StockLinkedSlot {
    id: i64,
    slot: Arc<TaskSlot>,
    flag: Arc<TaskCancellation>,
}

impl StockLinkedSlot {
    pub(crate) fn bind(
        root: &RetirementProducer, original: &Arc<TaskCancellation>, scheduler: u64,
        reserved: crate::scheduler::ordinary_ownership::StockLinkedReservation,
    ) -> Option<(Self, crate::scheduler::ordinary_ownership::BodyReceipt)> {
        let parent_id = reserved.parent();
        let parent = &root.slot;
        let scope = reserved.close_signal();
        if root.signed_shape() != Some(TypedResultShape::I32) || !parent.producer_only
            || parent.scheduler != scheduler
            || !parent.scope_close.as_ref().is_some_and(|ours| std::sync::Weak::ptr_eq(ours, &scope))
            || !task_record(parent_id).is_some_and(|slot| Arc::ptr_eq(&slot, parent)) {
            return None;
        }
        let id = next_task_id();
        if id <= 0 || id == parent_id { return None; }
        let (mut slot, flag) = task_slot_parts(None, Some(LinkedTaskParent {
            id: parent_id, slot: parent.clone(), cancel: original.clone(),
        }), scheduler, None, Some(scope), true);
        let child = Arc::get_mut(&mut slot)?.state.get_mut().ok()?;
        // Keep flag ancestry, not a TaskState edge with no charged count.
        drop(child.parent.take()?);
        let (body, terminal) = reserved.bind(id)?;
        child.ordinary_terminal = Some(terminal);
        Some((Self { id, slot, flag }, body))
    }

    pub(crate) fn id(&self) -> i64 { self.id }
    pub(crate) fn flag(&self) -> Arc<TaskCancellation> { self.flag.clone() }

    pub(crate) fn link(&mut self, root: &RetirementProducer, original: &Arc<TaskCancellation>) -> Option<()> {
        let parent = &root.slot;
        let edge = parent.clone();
        let child = Arc::get_mut(&mut self.slot)?.state.get_mut().ok()?;
        let mut state = parent.state.lock().ok()?;
        if child.parent.is_some() || state.parent.is_some() || state.terminal.is_some()
            || state.body_finished || state.ordinary_terminal.is_none() || state.children != 0
            || !state.active_cancel.as_ref().is_some_and(|p| Arc::ptr_eq(p, original))
            || !self.flag.includes(original) || original.is_cancelled() { return None; }
        let count = state.children.checked_add(1)?;
        // Sole after/ before switch. No allocation, callback, fallible op
        // or destructor between these stores under the original parent gate.
        state.children = count;
        child.parent = Some(edge);
        Some(())
    }

    pub(crate) fn publish(self, mut outcome: StockLinkedExit) -> StockLinkedExit {
        if outcome == StockLinkedExit::Cancelled && !self.flag.is_cancelled() { outcome = StockLinkedExit::Hard; }
        let (value, exit) = outcome.parts();
        task_finish_slot_with_body(None, Some(self.slot.clone()), value, exit, |_, _| {});
        let state = self.slot.state.lock().expect("linked terminal state");
        match (state.terminal, &state.return_value) {
            (Some(TaskOutcome::Completed), Some(TaskValue::I32(n))) => StockLinkedExit::Word(*n),
            (Some(TaskOutcome::Cancelled), None) => StockLinkedExit::Cancelled,
            _ => StockLinkedExit::Hard,
        }
    }

    #[cfg(test)]
    pub(crate) fn weak_for_fixture(&self) -> std::sync::Weak<TaskSlot> { Arc::downgrade(&self.slot) }
}

impl RetirementProducer {
    pub(crate) fn publish_linked_root(&self, id: i64, mut outcome: StockLinkedExit) {
        if self.signed_shape() != Some(TypedResultShape::I32)
            || !self.slot.producer_only || !task_record(id).is_some_and(|slot| Arc::ptr_eq(&slot, &self.slot)) {
            return;
        }
        let flag = self.slot.active_cancellation();
        if outcome == StockLinkedExit::Cancelled && !flag.is_some_and(|flag| flag.is_cancelled()) {
            outcome = StockLinkedExit::Hard;
        }
        let (value, exit) = outcome.parts();
        task_finish_slot_with_body(Some(id), Some(self.slot.clone()), value, exit, |_, _| {});
    }

    #[cfg(test)]
    pub(crate) fn linked_root_weak_for_fixture(&self) -> std::sync::Weak<TaskSlot> { Arc::downgrade(&self.slot) }
}

#[cfg(test)]
pub(crate) fn linked_index_for_fixture(id: i64) -> bool { task_record(id).is_some() }

// Linear request evidence. No boolean is produced until the original
// co-owned packet, producer index and accepted worker body have retired.
struct CancellationObservation {
    id: i64,
    pending: CompletionSubscription,
    owns_request: bool,
}

impl CancellationObservation {
    fn wait_retired(self, budget: Duration) -> Result<bool, &'static str> {
        let Self { id, pending, owns_request } = self;
        let terminal = pending.wait_scalar(budget)?;
        if task_record(id).is_some() { return Err("E_TYPED_TASK_STATE"); }
        match terminal {
            RetiredTerminal::Cancelled(WorkerExit::ValidReturn | WorkerExit::AtCancellationGate)
                if owns_request => Ok(true),
            RetiredTerminal::Cancelled(WorkerExit::HardFailure) => Err("E_TYPED_TASK_FAILED"),
            RetiredTerminal::Cancelled(_) => Err("E_TYPED_TASK_CANCELLED"),
            RetiredTerminal::Value(TaskValue::I32(_)) if !owns_request => Ok(false),
            RetiredTerminal::Rejected(_) => Err("E_TYPED_TASK_FAILED"),
            _ => Err("E_TYPED_TASK_STATE"),
        }
    }
}

/// Consumed exact observer; no VM stack, caller context or worker authority.
pub(crate) struct CompletionSubscription {
    slot: Arc<TaskSlot>,
    retirement: Arc<Retirement>,
    consumed: bool,
}

impl CompletionSubscription {
    pub(crate) fn wait_on_root(self, budget: Duration) -> Result<i32, &'static str> {
        narrow(self.wait_scalar(budget))
    }

    pub(crate) fn wait_on_root_int64(self, budget: Duration) -> Result<i64, &'static str> {
        match legacy_packet(self.wait_scalar(budget))? {
            TaskValue::I64(value) => Ok(value),
            _ => Err("E_TYPED_TASK_STATE"),
        }
    }

    fn wait_scalar(self, budget: Duration) -> TypedPacket {
        let start = Instant::now();
        let mut state = self.retirement.state.lock().map_err(|_| "E_TYPED_TASK_STATE")?;
        loop {
            if !scope_open(&self.slot) {
                return Err("E_TYPED_TASK_OWNER");
            }
            if let Some(packet) = state.packet.take() {
                return packet;
            }
            let left = budget.saturating_sub(start.elapsed());
            if left.is_zero() {
                // Do not change a terminal slot whose worker is retiring.
                drop(state);
                let slot = self.slot.state.lock().map_err(|_| "E_TYPED_TASK_STATE")?;
                if let Some(cancel) = &slot.active_cancel {
                    cancel.requested.store(true, Ordering::SeqCst);
                }
                return Err("E_TYPED_TASK_TIMEOUT");
            }
            state = self.retirement.ready.wait_timeout(state, left)
                .map_err(|_| "E_TYPED_TASK_STATE")?.0;
        }
    }
}

impl Future for CompletionSubscription {
    type Output = Result<i32, &'static str>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if self.consumed {
            return Poll::Ready(Err("E_TYPED_TASK_STATE"));
        }
        let next = cx.waker().clone();
        let (packet, superseded) = {
            let mut state = self.retirement.state.lock().expect("typed retirement");
            if !scope_open(&self.slot) {
                (Some(Err("E_TYPED_TASK_OWNER")), state.waker.take())
            } else if let Some(packet) = state.packet.take() {
                (Some(packet), state.waker.take())
            } else {
                (None, state.waker.replace(next))
            }
        };
        // Drop can release a continuation; never do it under the gate.
        drop(superseded);
        match packet {
            Some(packet) => {
                self.consumed = true;
                Poll::Ready(narrow(packet))
            }
            None => Poll::Pending,
        }
    }
}

impl Drop for CompletionSubscription {
    fn drop(&mut self) {
        let waker = self.retirement.state.lock().ok().and_then(|mut state| state.waker.take());
        drop(waker);
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod linked_i32_fixture {
    use super::*;

    /// The separately admitted worker-to-worker I32 route has no numeric public
    /// observer and cannot call the stock root reservation/subscription entry.
    pub(crate) struct LinkedI32Producer { id: i64, slot: Arc<TaskSlot> }
    pub(crate) struct LinkedI32Published(LinkedI32Producer);

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(crate) enum LinkedI32Exit { Value(i32), Cancelled, Failed, Refused }

    pub(crate) struct LinkedI32Packet {
        child: i64,
        outcome: LinkedI32Exit,
    }

    impl LinkedI32Packet {
        pub(crate) fn child(&self) -> i64 { self.child }
        pub(crate) fn outcome(self) -> LinkedI32Exit { self.outcome }
    }

    pub(crate) fn reserve_linked_i32(
        original_cancel: &Arc<TaskCancellation>, scheduler: u64,
        offer: crate::scheduler::ordinary_ownership::LinkedI32Reservation,
    ) -> Option<(i64, Arc<TaskCancellation>, crate::scheduler::ordinary_ownership::BodyReceipt, LinkedI32Producer)> {
        use crate::scheduler::ordinary_ownership::Route;
        let (parent_id, reserved) = offer.take();
        let id = next_task_id();
        if id <= 0 || id == parent_id { return None; }
        let scope = reserved.close_signal();
        let parent = task_record(parent_id)?;
        if !parent.producer_only || parent.scheduler != scheduler
            || !parent.scope_close.as_ref().is_some_and(|ours| std::sync::Weak::ptr_eq(ours, &scope))
        {
            return None;
        }
        {
            let mut state = parent.state.lock().ok()?;
            if state.parent.is_some() || state.terminal.is_some() || state.body_finished
                || state.ordinary_terminal.is_none() || state.children != 0
                || !state.active_cancel.as_ref().is_some_and(|a| Arc::ptr_eq(a, original_cancel))
                || original_cancel.is_cancelled()
            {
                return None;
            }
            state.children = state.children.checked_add(1)?;
        }
        // No refused/early return path between owning the linked count and an
        // actual child slot bound to that count; no awaits, waits or caller token.
        let linked = LinkedTaskParent { id: parent_id, slot: parent, cancel: Arc::clone(original_cancel) };
        let (body, terminal) = reserved.bind(id, Some(parent_id), Route::Ordinary);
        let (slot, cancel) = task_slot_parts(None, Some(linked), scheduler, Some(terminal), Some(scope), true);
        let previous = task_table().lock().expect("private linked Task index").insert(id, Arc::clone(&slot));
        assert!(previous.is_none(), "unique private Task id");
        Some((id, cancel, body, LinkedI32Producer { id, slot }))
    }

    impl LinkedI32Producer {
        pub(crate) fn publish(self, exit: LinkedI32Exit) -> LinkedI32Published {
            let (value, body_exit) = match exit {
                LinkedI32Exit::Value(value) => (Some(TaskValue::I32(value)), TaskBodyExit::Completed),
                LinkedI32Exit::Cancelled => (None, TaskBodyExit::Completed),
                LinkedI32Exit::Failed | LinkedI32Exit::Refused => (None, TaskBodyExit::Refused),
            };
            // A genuine hard failure uses the unmasked Failed transition. This
            // differs from treating an error string as compliant cancellation.
            task_finish_slot_with_body(Some(self.id), Some(Arc::clone(&self.slot)),
                value, body_exit, |_, _| {});
            LinkedI32Published(self)
        }
    }

    impl LinkedI32Published {
        /// Called exactly once, after the child payload, ticket and BodyReceipt
        /// have retired. The legacy no-parent registry removal is left untouched.
        pub(crate) fn after_worker_retired(self) -> LinkedI32Packet {
            let LinkedI32Producer { id, slot } = self.0;
            let real = {
                let state = slot.state.lock().expect("retired private linked Task");
                match (state.terminal, state.return_value.as_ref()) {
                    (Some(TaskOutcome::Completed), Some(TaskValue::I32(n))) => LinkedI32Exit::Value(*n),
                    (Some(TaskOutcome::Cancelled), None) => LinkedI32Exit::Cancelled,
                    _ => LinkedI32Exit::Failed,
                }
            };
            let removed = {
                use std::collections::hash_map::Entry;
                let mut table = task_table().lock().expect("private linked Task index");
                match table.entry(id) {
                    Entry::Occupied(entry) if Arc::ptr_eq(entry.get(), &slot) => Some(entry.remove()),
                    _ => None,
                }
            };
            let outcome = if removed.is_some() { real } else { LinkedI32Exit::Failed };
            drop((removed, slot));
            LinkedI32Packet { child: id, outcome }
        }
    }

    #[cfg(test)]
    impl CompletionSubscription {
        pub(crate) fn cancel_linked_parent_fixture(&self, root: RootThread, scheduler: u64) -> bool {
            root.is_current() && self.slot.scheduler == scheduler && task_cancel_slot(&self.slot)
        }
    }


}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) use linked_i32_fixture::{
    LinkedI32Exit, LinkedI32Packet, LinkedI32Producer, reserve_linked_i32,
};

pub(crate) fn reserve(
    owner: RootThread, scheduler: u64,
    reservation: crate::scheduler::ordinary_ownership::Reservation,
) -> Option<(i64, Arc<TaskCancellation>, crate::scheduler::ordinary_ownership::BodyReceipt, Observer)> {
    reserve_width(owner, scheduler, ResultWidth::I32, reservation)
}

pub(crate) fn reserve_width(
    owner: RootThread, scheduler: u64, width: ResultWidth,
    reservation: crate::scheduler::ordinary_ownership::Reservation,
) -> Option<(i64, Arc<TaskCancellation>, crate::scheduler::ordinary_ownership::BodyReceipt, Observer)> {
    reserve_tagged(owner, scheduler, width, None, reservation)
}

pub(crate) fn reserve_record(
    owner: RootThread, scheduler: u64, tag: StockRecordTag,
    reservation: crate::scheduler::ordinary_ownership::Reservation,
) -> Option<(i64, Arc<TaskCancellation>, crate::scheduler::ordinary_ownership::BodyReceipt, Observer)> {
    reserve_tagged(owner, scheduler, ResultWidth::Record, Some(tag), reservation)
}

fn reserve_tagged(
    owner: RootThread, scheduler: u64, width: ResultWidth, record: Option<StockRecordTag>,
    reservation: crate::scheduler::ordinary_ownership::Reservation,
) -> Option<(i64, Arc<TaskCancellation>, crate::scheduler::ordinary_ownership::BodyReceipt, Observer)> {
    if !owner.is_current() || (width == ResultWidth::Record) != record.is_some()
        || record.as_ref().is_some_and(|tag| tag.key.is_empty()
            || tag.key.len() > crate::ir::STOCK_TYPED_RECORD_KEY_BYTES || !(1..=4).contains(&tag.fields))
    {
        return None; // the unbound reservation rolls back; no task or queue ticket
    }
    let (id, cancel, body) = create_producer_only_task_state(scheduler, reservation);
    // Only the local producer has the id. Pin before enqueue; ordinary numeric
    // observation is forbidden and terminal publication retires the index.
    let slot = task_record(id).expect("unsubmitted producer");
    Some((id, cancel, body.expect("bound producer"), Observer { id, slot, owner, retirement: None, width, record }))
}

#[cfg(test)]
pub(crate) fn complete(id: i64, n: i32) { task_finish_value(id, TaskValue::I32(n)); }

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) fn settle_checked_deadline(id: i64, outcome: crate::scheduler::typed_deadline::Terminal) {
    use crate::scheduler::typed_deadline::Terminal;
    let (outcome, value) = match outcome {
        Terminal::Completed(n) => (TaskOutcome::Completed, Some(TaskValue::I32(n))),
        Terminal::Failed(_) => (TaskOutcome::Failed, None),
        Terminal::Cancelled => (TaskOutcome::Cancelled, None),
    };
    // The private one-frame gate already chose cancellation versus commit.
    // Later scope close cannot retroactively cancel that decision.
    task_finish_with(id, value, |_, state| state.outcome = outcome);
}

impl Observer {
    // Only the normal leaf offer prepares this pair. Deadline keeps its
    // original close and observation protocol.
    #[cfg(test)]
    pub(crate) fn prepare_retirement(&mut self) -> RetirementProducer {
        self.prepare_retirement_with_group(None)
    }

    pub(crate) fn prepare_retirement_with_group(&mut self, group: Option<join_all::Watch>) -> RetirementProducer {
        assert!(self.retirement.is_none(), "typed dispatch is unique");
        let retirement = Arc::new(Retirement::default());
        self.retirement = Some(retirement.clone());

        RetirementProducer { slot: self.slot.clone(), retirement, width: self.width, record: self.record.clone(), group }
    }

    pub(crate) fn subscribe(self, scheduler: u64) -> Result<CompletionSubscription, &'static str> {
        self.subscribe_width(scheduler, ResultWidth::I32)
    }

    pub(crate) fn subscribe_width(self, scheduler: u64, width: ResultWidth) -> Result<CompletionSubscription, &'static str> {
        if !self.owner.is_current() || self.slot.scheduler != scheduler || !scope_open(&self.slot) {
            return Err("E_TYPED_TASK_OWNER");
        }
        if self.width != width { return Err("E_TYPED_TASK_STATE"); }
        let retirement = self.retirement.ok_or("E_TYPED_TASK_STATE")?;
        Ok(CompletionSubscription { slot: self.slot, retirement, consumed: false })
    }

    // Request cancellation using the consumed original observer, not a
    // registry-addressable Wang Task handle or a caller cancellation token.
    fn begin_cancel(self, scheduler: u64) -> Result<CancellationObservation, &'static str> {
        let id = self.id;
        let pending = self.subscribe(scheduler)?;
        let owns_request = {
            let state = pending.slot.state.lock().map_err(|_| "E_TYPED_TASK_STATE")?;
            if !scope_open(&pending.slot) { return Err("E_TYPED_TASK_OWNER"); }
            match state.terminal {
                Some(TaskOutcome::Completed) => false, // proof still owed
                Some(TaskOutcome::Cancelled) => return Err("E_TYPED_TASK_CANCELLED"),
                Some(TaskOutcome::Failed) => return Err("E_TYPED_TASK_FAILED"),
                None => {
                    let flag = state.active_cancel.as_ref().ok_or("E_TYPED_TASK_STATE")?;
                    if flag.is_cancelled() || flag.requested.swap(true, Ordering::SeqCst) {
                        return Err("E_TYPED_TASK_CANCELLED");
                    }
                    true
                }
            }
        };
        Ok(CancellationObservation { id, pending, owns_request })
    }

    pub(crate) fn cancel_and_wait_retired(self, scheduler: u64, budget: Duration) -> Result<bool, &'static str> {
        self.begin_cancel(scheduler)?.wait_retired(budget)
    }

    pub(crate) fn wait_retired_join_result(
        self, scheduler: u64, budget: Duration, expected: TypedResultShape,
    ) -> Result<crate::value::InlineSumValue, &'static str> {
        let width = match expected { TypedResultShape::I32 => ResultWidth::I32, TypedResultShape::I64 => ResultWidth::I64 };
        let packet = self.subscribe_width(scheduler, width)?.wait_scalar(budget)?;
        join_result_value(expected, packet)
    }

    pub(crate) fn wait_retired_int32_terminal(
        self, scheduler: u64, budget: Duration,
    ) -> Result<RetiredInt32, &'static str> {
        match self.subscribe(scheduler)?.wait_scalar(budget)? {
            RetiredTerminal::Value(TaskValue::I32(value)) => Ok(RetiredInt32::Value(value)),
            RetiredTerminal::Rejected(proof) => Ok(RetiredInt32::Rejected(proof)),
            RetiredTerminal::Cancelled(_) => Err("E_TYPED_TASK_CANCELLED"),
            _ => Err("E_TYPED_TASK_STATE"),
        }
    }

    pub(crate) fn wait_retired(self, scheduler: u64, budget: Duration) -> Result<i32, &'static str> {
        match self.wait_retired_int32_terminal(scheduler, budget)? {
            RetiredInt32::Value(value) => Ok(value),
            RetiredInt32::Rejected(_) => {
                #[cfg(test)]
                RETIRED_AUTHORED_REJECTIONS.with(|count| count.set(count.get() + 1));
                Err("E_TYPED_TASK_FAILED")
            }
        }
    }

    pub(crate) fn wait_retired_int64(self, scheduler: u64, budget: Duration) -> Result<i64, &'static str> {
        self.subscribe_width(scheduler, ResultWidth::I64)?.wait_on_root_int64(budget)
    }


    pub(crate) fn wait_retired_record(
        self, scheduler: u64, budget: Duration, key: &str, fields: u8,
    ) -> Result<[u32; 4], &'static str> {
        if !self.record.as_ref().is_some_and(|tag| tag.key.as_ref() == key && tag.fields == fields) {
            return Err("E_TYPED_TASK_STATE");
        }
        match legacy_packet(self.subscribe_width(scheduler, ResultWidth::Record)?.wait_scalar(budget))? {
            TaskValue::Record(tag, bits) if tag.key.as_ref() == key && tag.fields == fields && tag.canonical(&bits) => Ok(bits),
            _ => Err("E_TYPED_TASK_STATE"),
        }
    }

    #[cfg(test)]
    pub(crate) fn wait(self, scheduler: u64, budget: Duration) -> Result<i32, &'static str> {
        self.wait_inner(scheduler, budget, true)
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn wait_checked_deadline_until(self, scheduler: u64, until: Instant) -> Result<i32, &'static str> {
        let Self { slot, owner, .. } = self;
        if !owner.is_current() || slot.scheduler != scheduler {
            return Err("E_TYPED_TASK_OWNER");
        }
        loop {
            if Instant::now() >= until {
                return Err("E_TYPED_TASK_TIMEOUT");
            }
            match slot.state.try_lock() {
                Ok(state) => {
                    if !slot.scope_close.as_ref().and_then(std::sync::Weak::upgrade)
                        .is_some_and(|closed| !closed.load(Ordering::SeqCst))
                    {
                        return Err("E_TYPED_TASK_OWNER");
                    }
                    if let Some(status) = state.terminal {
                        if Instant::now() >= until {
                            return Err("E_TYPED_TASK_TIMEOUT");
                        }
                        return match (status, state.return_value.as_ref()) {
                            (TaskOutcome::Completed, Some(TaskValue::I32(n))) => Ok(*n),
                            (TaskOutcome::Failed, None) => Err("E_TYPED_TASK_FAILED"),
                            (TaskOutcome::Cancelled, None) => Err("E_TYPED_TASK_CANCELLED"),
                            _ => Err("E_TYPED_TASK_STATE"),
                        };
                    }
                }
                Err(std::sync::TryLockError::WouldBlock) => {}
                Err(std::sync::TryLockError::Poisoned(_)) => return Err("E_TYPED_TASK_STATE"),
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("E_TYPED_TASK_TIMEOUT");
            }
            // Only the root retries; no worker ownership or arbitrary
            // timeout callback can escape the exact staged scope.
            std::thread::sleep(left.min(Duration::from_millis(1)));
        }
    }

    #[cfg(test)]
    fn wait_inner(self, scheduler: u64, budget: Duration, notify_legacy: bool) -> Result<i32, &'static str> {
        let Self { slot, owner, .. } = self;
        if !owner.is_current() || slot.scheduler != scheduler {
            return Err("E_TYPED_TASK_OWNER");
        }
        let start = Instant::now();
        let mut state = slot.state.lock().map_err(|_| "E_TYPED_TASK_STATE")?;
        loop {
            if !slot.scope_close.as_ref().and_then(std::sync::Weak::upgrade)
                .is_some_and(|closed| !closed.load(Ordering::SeqCst))
            {
                return Err("E_TYPED_TASK_OWNER");
            }
            if let Some(outcome) = state.terminal {
                return match (outcome, state.return_value.as_ref()) {
                    (TaskOutcome::Completed, Some(TaskValue::I32(n))) => Ok(*n),
                    (TaskOutcome::Failed, None) => Err("E_TYPED_TASK_FAILED"),
                    (TaskOutcome::Cancelled, None) => Err("E_TYPED_TASK_CANCELLED"),
                    _ => Err("E_TYPED_TASK_STATE"),
                };
            }
            let left = budget.saturating_sub(start.elapsed());
            if left.is_zero() {
                if notify_legacy {
                    state.active_cancel.as_ref().ok_or("E_TYPED_TASK_STATE")?
                        .requested.store(true, Ordering::SeqCst);
                }
                return Err("E_TYPED_TASK_TIMEOUT");
            }
            state = slot.finished.wait_timeout(state, left).map_err(|_| "E_TYPED_TASK_STATE")?.0;
        }
    }
}

#[test]
fn retired_record_requires_original_nominal_key_and_zero_unused_words() {
    let root = RootThread::capture().unwrap();
    let (ledger, entry) = crate::scheduler::ordinary_ownership::Ledger::test_entry();
    let tag = StockRecordTag { key: Arc::from("m0::Score"), fields: 2 };
    for (requested, expected) in [
        ("m0::Mirror", Err("E_TYPED_TASK_STATE")),
        ("m1::Score", Err("E_TYPED_TASK_STATE")), // Same short name is not identity.
        ("m0::Score", Ok([7, 9, 0, 0])),
    ] {
        let (id, flag, body, mut observer) = reserve_record(root, 41, tag.clone(), entry.reserve().unwrap()).unwrap();
        let producer = observer.prepare_retirement();
        body.reject_offer(); // Pure slot protocol control, not a real worker.
        assert!(!producer.complete_record(id, [7, 9, 42, 0]));
        assert!(producer.complete_record(id, [7, 9, 0, 0]));
        drop((flag, body));
        producer.after_worker_retired(None, WorkerExit::HardFailure);
        assert_eq!(observer.wait_retired_record(41, Duration::ZERO, requested, 2), expected);
        assert_eq!(ledger.snapshot().1, 0);
    }
}

#[test]
fn typed_physical_root_owns_admission_observation_and_timeout_request() {
    use crate::scheduler::ordinary_ownership::{Event, Ledger};

    const SCHEDULER: u64 = 832;
    let root = RootThread::capture().expect("owner is not a Wang worker");
    let (ledger, entry) = Ledger::test_entry();
    let (ready_id, ready_cancel, ready_body, ready) =
        reserve(root, SCHEDULER, entry.reserve().unwrap()).unwrap();
    let (live_id, live_cancel, live_body, live) =
        reserve(root, SCHEDULER, entry.reserve().unwrap()).unwrap();
    ready_body.reject_offer(); // deterministic private state, not a worker dispatch
    live_body.reject_offer();
    complete(ready_id, i32::MIN);
    let unbound = entry.reserve().unwrap();

    // An unrelated ambient Rust thread is also given Wang ID 1; that
    // role and the matching scheduler must not grant it this observer.
    let foreign = std::thread::spawn(move || {
        assert_eq!(thread_id(), 1);
        assert!(!root.is_current());
        let admission = reserve(root, SCHEDULER, unbound).is_none();
        let settled = ready.wait(SCHEDULER, Duration::ZERO);
        let pending = live.wait(SCHEDULER, Duration::ZERO);
        (admission, settled, pending)
    }).join().unwrap();
    assert_eq!(foreign, (true, Err("E_TYPED_TASK_OWNER"), Err("E_TYPED_TASK_OWNER")));
    assert!(!ready_cancel.is_cancelled());
    assert!(!live_cancel.is_cancelled());
    assert_eq!(super::probe_scope(live_id), (0, false, false));
    let (reserved, active, events) = ledger.snapshot();
    assert_eq!((reserved, active), (0, 2));
    assert_eq!(events.iter().filter(|event| matches!(event, Event::Bound(..))).count(), 2);
    assert_eq!(events.iter().filter(|event| matches!(event, Event::Terminal(..))).count(), 1);
    complete(live_id, i32::MAX);
    drop((ready_body, live_body));

    let (owner_id, _, owner_body, owner) =
        reserve(root, SCHEDULER, entry.reserve().unwrap()).unwrap();
    owner_body.reject_offer();
    complete(owner_id, i32::MIN);
    assert_eq!(owner.wait(SCHEDULER, Duration::ZERO), Ok(i32::MIN));
    drop(owner_body);
    let (reserved, active, events) = ledger.snapshot();
    assert_eq!((reserved, active), (0, 0));
    assert_eq!(events.iter().filter(|event| matches!(event, Event::Terminal(_, TaskOutcome::Completed))).count(), 3);
    assert_eq!(events.iter().filter(|event| matches!(event, Event::Retired(_))).count(), 3);
}

#[test]
fn typed_observer_private_retired_and_bounded() {
    use crate::scheduler::ordinary_ownership::{Event, Ledger};
    let root = RootThread::capture().unwrap();
    for (case, expected) in [
        (0, Ok(i32::MIN)), (1, Ok(i32::MAX)), (2, Err("E_TYPED_TASK_CANCELLED")),
        (3, Err("E_TYPED_TASK_FAILED")), (4, Err("E_TYPED_TASK_STATE")),
        (5, Err("E_TYPED_TASK_TIMEOUT")), (6, Err("E_TYPED_TASK_OWNER")),
    ] {
        let (ledger, owner) = Ledger::test_entry();
        let (id, flag, body, observer) = reserve(root, 31, owner.reserve().unwrap()).unwrap();
        assert!(observed_task_record(id).is_none());
        let weak = Arc::downgrade(&observer.slot);
        body.reject_offer(); // private state harness; real queue covered separately
        match case {
            0 => complete(id, i32::MIN),
            1 => complete(id, i32::MAX),
            2 => { flag.requested.store(true, Ordering::SeqCst); complete(id, 1); }
            3 => { task_mark_failed(id); complete(id, 1); }
            4 => task_finish(id),
            5 | 6 => {}
            _ => unreachable!(),
        }
        assert_eq!(observer.wait(if case == 6 { 32 } else { 31 }, Duration::ZERO), expected);
        if case == 5 { assert!(flag.is_cancelled()); }
        task_finish(id);
        drop(body);
        assert!(weak.upgrade().is_none());
        let (reserved, active, events) = ledger.snapshot();
        assert_eq!((reserved, active), (0, 0));
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Terminal(_, _))).count(), 1);
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Retired(_))).count(), 1);
    }
}

#[test]
fn typed_completion_subscription_wakes_once_after_retirement_and_never_replays() {
    use crate::scheduler::ordinary_ownership::{Event, Ledger};
    use std::sync::atomic::AtomicUsize;
    use std::task::Wake;

    #[derive(Default)]
    struct Counter(AtomicUsize);
    impl Wake for Counter {
        fn wake(self: Arc<Self>) { self.0.fetch_add(1, Ordering::SeqCst); }
    }
    let root = RootThread::capture().unwrap();
    for expected in [Ok(i32::MIN), Err("E_TYPED_TASK_CANCELLED"), Err("E_TYPED_TASK_FAILED")] {
        let (ledger, entry) = Ledger::test_entry();
        let (id, flag, body, mut observer) = reserve(root, 31, entry.reserve().unwrap()).unwrap();
        let producer = observer.prepare_retirement();
        body.reject_offer(); // deterministic ledger harness, with no real dispatch
        let slot = Arc::downgrade(&observer.slot);
        let mut pending = observer.subscribe(31).unwrap();
        let counter = Arc::new(Counter::default());
        let waker = Waker::from(counter.clone());
        let mut cx = Context::from_waker(&waker);
        assert_eq!(Pin::new(&mut pending).poll(&mut cx), Poll::Pending);
        match expected {
            Err("E_TYPED_TASK_CANCELLED") => flag.requested.store(true, Ordering::SeqCst),
            Err("E_TYPED_TASK_FAILED") => task_mark_failed(id),
            _ => {}
        }
        complete(id, i32::MIN);
        assert!(task_record(id).is_none(), "the original producer unindexed");
        assert_eq!(Pin::new(&mut pending).poll(&mut cx), Poll::Pending);
        assert_eq!(counter.0.load(Ordering::SeqCst), 0);
        assert_eq!(ledger.snapshot().1, 1);
        drop((flag, body));
        assert_eq!(ledger.snapshot().1, 0);
        producer.after_worker_retired(None, WorkerExit::HardFailure);
        assert_eq!(counter.0.load(Ordering::SeqCst), 1);
        assert_eq!(Pin::new(&mut pending).poll(&mut cx), Poll::Ready(expected));
        assert_eq!(Pin::new(&mut pending).poll(&mut cx), Poll::Ready(Err("E_TYPED_TASK_STATE")));
        drop(pending);
        assert!(slot.upgrade().is_none());
        assert_eq!(ledger.snapshot().2.iter().filter(|event| matches!(event, Event::Retired(_))).count(), 1);
    }
}

#[test]
fn join_result_scalar_contract_preserves_full_i64_and_refuses_foreign_carriers() {
    use crate::types::InlineVariant;
    for expected in [i64::MIN, 9_007_199_254_740_993, i64::MAX] {
        let checked = join_result_value(TypedResultShape::I64,
            RetiredTerminal::Value(TaskValue::I64(expected))).unwrap();
        assert_eq!(checked.variant(), InlineVariant::Ok);
        assert_eq!(checked.split_words(), Some((expected as u64, 0)));
        assert!(matches!(checked.payload(), Some(Value::Int(actual)) if actual == expected));
    }
    // The same ordinary checked codec used by authenticated rejections
    // canonically clears unused upper payload bits for the Int32 Err lane.
    let err = crate::value::InlineSumValue::new(TypedResultShape::I64.layout(),
        InlineVariant::Err, Some(&Value::Int(1))).unwrap();
    assert_eq!(err.split_words(), Some((1, 1)));
    let record = StockRecordTag { key: Arc::from("m0::Other"), fields: 1 };
    for forged in [
        RetiredTerminal::Value(TaskValue::I32(7)),
        RetiredTerminal::Value(TaskValue::Record(record.clone(), [7, 0, 0, 0])),
        RetiredTerminal::Value(TaskValue::Record(record, [7, 0, 0, 1])),
    ] {
        assert!(matches!(join_result_value(TypedResultShape::I64, forged), Err("E_TYPED_TASK_STATE")));
    }
    assert!(matches!(join_result_value(TypedResultShape::I64,
        RetiredTerminal::Cancelled(WorkerExit::AtCancellationGate)), Err("E_TYPED_TASK_CANCELLED")));

    let root = RootThread::capture().unwrap();
    let (ledger, entry) = crate::scheduler::ordinary_ownership::Ledger::test_entry();
    for scheduler in [41, 42] {
        let (id, flag, body, mut observer) = reserve(root, 41, entry.reserve().unwrap()).unwrap();
        let producer = observer.prepare_retirement();
        body.reject_offer();
        complete(id, 7);
        drop(body);
        producer.after_worker_retired(None, WorkerExit::ValidReturn);
        assert!(matches!(observer.wait_retired_join_result(scheduler, Duration::ZERO, TypedResultShape::I64),
            Err(code) if code == if scheduler == 41 { "E_TYPED_TASK_STATE" } else { "E_TYPED_TASK_OWNER" }));
        assert!(!flag.is_cancelled());
        assert_eq!(ledger.snapshot().1, 0);
    }
}

#[test]
fn cancel_and_join_requires_original_request_terminal_and_body_retirement() {
    let root = RootThread::capture().unwrap();
    for case in 0..9 {
        let (ledger, close, entry) = crate::scheduler::ordinary_ownership::Ledger::test_scope();
        let (id, flag, body, mut observer) = reserve(root, 41, entry.reserve().unwrap()).unwrap();
        let producer = observer.prepare_retirement();
        body.reject_offer(); // control the exact private slot's order without dispatch
        match case {
            0 => {
                let request = observer.begin_cancel(41).unwrap();
                assert!(flag.is_cancelled());
                complete(id, 7);
                assert!(task_record(id).is_none());
                assert_eq!(ledger.snapshot().1, 1); // result exists, but the body still owns retirement
                drop(body);
                producer.after_worker_retired(None, WorkerExit::ValidReturn);
                assert_eq!(request.wait_retired(Duration::ZERO), Ok(true));
            }
            1 => {
                complete(id, 7);
                drop(body);
                producer.after_worker_retired(None, WorkerExit::HardFailure);
                assert_eq!(observer.cancel_and_wait_retired(41, Duration::ZERO), Ok(false));
                assert!(!flag.is_cancelled());
            }
            2 => {
                let request = observer.begin_cancel(41).unwrap();
                complete(id, 7);
                assert_eq!(request.wait_retired(Duration::ZERO), Err("E_TYPED_TASK_TIMEOUT"));
                drop(body);
                producer.after_worker_retired(None, WorkerExit::HardFailure);
            }
            3 => {
                assert_eq!(observer.cancel_and_wait_retired(42, Duration::ZERO), Err("E_TYPED_TASK_OWNER"));
                assert!(!flag.is_cancelled());
                complete(id, 7);
                drop(body);
                producer.after_worker_retired(None, WorkerExit::HardFailure);
            }
            4 => {
                flag.requested.store(true, Ordering::SeqCst);
                complete(id, 7);
                drop(body);
                producer.after_worker_retired(None, WorkerExit::HardFailure);
                assert_eq!(observer.cancel_and_wait_retired(41, Duration::ZERO), Err("E_TYPED_TASK_CANCELLED"));
            }
            5 => {
                let request = observer.begin_cancel(41).unwrap();
                close.try_close_checked_deadline().unwrap();
                complete(id, 7);
                drop(body);
                producer.after_worker_retired(None, WorkerExit::HardFailure);
                assert_eq!(request.wait_retired(Duration::ZERO), Err("E_TYPED_TASK_OWNER"));
            }
            6 => {
                task_mark_failed(id);
                task_finish(id);
                drop(body);
                producer.after_worker_retired(None, WorkerExit::HardFailure);
                assert_eq!(observer.cancel_and_wait_retired(41, Duration::ZERO), Err("E_TYPED_TASK_FAILED"));
            }
            7 => {
                let request = observer.begin_cancel(41).unwrap();
                assert!(flag.is_cancelled());
                task_finish(id);
                drop(body);
                producer.after_worker_retired(None, WorkerExit::AtCancellationGate);
                assert_eq!(request.wait_retired(Duration::ZERO), Ok(true));
            }
            _ => {
                // The real worker failed before the owner's request. The
                // legacy scheduler observes cancellation before marking
                // failure, so the slot still publishes Cancelled.
                let exit = WorkerExit::HardFailure;
                let request = observer.begin_cancel(41).unwrap();
                assert!(flag.is_cancelled());
                task_finish(id);
                assert_eq!(producer.slot.state.lock().unwrap().terminal, Some(TaskOutcome::Cancelled));
                drop(body);
                producer.after_worker_retired(None, exit);
                assert_eq!(request.wait_retired(Duration::ZERO), Err("E_TYPED_TASK_FAILED"));
            }
        }
        assert_eq!(ledger.snapshot().1, 0);
    }
}

#[test]
fn cancel_and_join_retires_only_its_slot_with_an_independent_sibling_live() {
    let root = RootThread::capture().unwrap();
    const SCHEDULER: u64 = 41;
    for cancellation_won in [false, true] {
        let (ledger, entry) = crate::scheduler::ordinary_ownership::Ledger::test_entry();
        let (first_id, first_cancel, first_body, mut first) =
            reserve(root, SCHEDULER, entry.reserve().unwrap()).unwrap();
        let (peer_id, peer_cancel, peer_body, mut peer) =
            reserve(root, SCHEDULER, entry.reserve().unwrap()).unwrap();
        let first_producer = first.prepare_retirement();
        let peer_producer = peer.prepare_retirement();
        first_body.reject_offer(); // Control publication order without dispatch.
        peer_body.reject_offer();
        let stopped = if cancellation_won {
            let pending = first.begin_cancel(SCHEDULER).unwrap();
            task_finish(first_id);
            assert!(task_record(first_id).is_none());
            assert_eq!(ledger.snapshot().1, 2, "terminal publication is not physical retirement");
            drop(first_body);
            first_producer.after_worker_retired(None, WorkerExit::AtCancellationGate);
            pending.wait_retired(Duration::ZERO)
        } else {
            complete(first_id, 7);
            drop(first_body);
            first_producer.after_worker_retired(None, WorkerExit::ValidReturn);
            first.cancel_and_wait_retired(SCHEDULER, Duration::ZERO)
        };
        assert_eq!(stopped, Ok(cancellation_won));
        assert_eq!(first_cancel.is_cancelled(), cancellation_won);
        assert!(task_record(first_id).is_none());
        assert_eq!(ledger.snapshot().1, 1);
        assert!(task_record(peer_id).is_some());
        assert!(!peer_cancel.is_cancelled());
        complete(peer_id, 9);
        drop(peer_body);
        peer_producer.after_worker_retired(None, WorkerExit::ValidReturn);
        assert_eq!(peer.wait_retired(SCHEDULER, Duration::ZERO), Ok(9));
        assert!(task_record(peer_id).is_none());
        assert_eq!(ledger.snapshot().1, 0);
    }
}

#[test]
fn authenticated_failure_publication_orders_explicit_and_scope_cancellation() {
    let root = RootThread::capture().unwrap();
    for (scope_cancellation, cancel_before_publication) in
        [(false, true), (false, false), (true, true), (true, false)]
    {
        let (ledger, close, entry) = crate::scheduler::ordinary_ownership::Ledger::test_scope();
        let (id, flag, body, mut observer) = reserve(root, 41, entry.reserve().unwrap()).unwrap();
        let producer = observer.prepare_retirement();
        body.reject_offer(); // terminal-order harness; no fake authored proof
        task_mark_failed(id);
        let cancel = || {
            if scope_cancellation {
                close.try_close_checked_deadline().unwrap();
            } else {
                assert_eq!(task_cancel_slot(&producer.slot), cancel_before_publication);
            }
        };
        if cancel_before_publication { cancel(); }
        let frozen = producer.confirm_uncancelled_failed_publication(id);
        if !cancel_before_publication { cancel(); }
        assert_eq!(frozen, !cancel_before_publication);
        assert_eq!(producer.slot.state.lock().unwrap().terminal, Some(TaskOutcome::Failed));
        assert!(task_record(id).is_none());
        assert!(!producer.confirm_uncancelled_failed_publication(id));
        drop((flag, body));
        producer.after_worker_retired(None, WorkerExit::HardFailure);
        assert_eq!(ledger.snapshot().1, 0);
    }
}

#[test]
fn classified_int32_wait_never_returns_unproved_failure_as_data() {
    let root = RootThread::capture().unwrap();
    let (ledger, entry) = crate::scheduler::ordinary_ownership::Ledger::test_entry();
    for (scheduler, ended, expected) in [
        (41, false, "E_TYPED_TASK_TIMEOUT"),
        (42, true, "E_TYPED_TASK_OWNER"),
        (41, true, "E_TYPED_TASK_FAILED"),
    ] {
        let (id, flag, body, mut observer) = reserve(root, 41, entry.reserve().unwrap()).unwrap();
        let producer = observer.prepare_retirement();
        body.reject_offer(); // no authenticated worker invocation
        if ended {
            task_mark_failed(id);
            task_finish(id);
            drop((flag, body));
            producer.after_worker_retired(None, WorkerExit::HardFailure);
            assert_eq!(observer.wait_retired_int32_terminal(scheduler, Duration::ZERO), Err(expected));
        } else {
            assert_eq!(observer.wait_retired_int32_terminal(scheduler, Duration::ZERO), Err(expected));
            assert!(flag.is_cancelled());
            task_finish(id);
            drop((flag, body));
        }
        assert_eq!(ledger.snapshot().1, 0);
    }
}

#[test]
fn typed_retirement_refuses_wrong_owner_cancels_active_timeout_and_replays_no_wake() {
    use crate::scheduler::ordinary_ownership::Ledger;
    let root = RootThread::capture().unwrap();
    let (ledger, entry) = Ledger::test_entry();

    let (id, flag, body, mut observer) = reserve(root, 41, entry.reserve().unwrap()).unwrap();
    let producer = observer.prepare_retirement();
    assert!(matches!(observer.subscribe(42), Err("E_TYPED_TASK_OWNER")));
    assert!(!flag.is_cancelled());
    body.reject_offer();
    task_mark_failed(id);
    task_finish(id);
    drop((flag, body));
    drop(producer); // The queue refused it: no authorized subscription escapes.
    assert_eq!(ledger.snapshot().1, 0);

    let (id, flag, body, mut observer) = reserve(root, 41, entry.reserve().unwrap()).unwrap();
    let producer = observer.prepare_retirement();
    body.reject_offer();
    assert_eq!(observer.wait_retired(41, Duration::ZERO), Err("E_TYPED_TASK_TIMEOUT"));
    assert!(flag.is_cancelled());
    complete(id, i32::MAX);
    drop((flag, body));
    producer.after_worker_retired(None, WorkerExit::HardFailure);
    assert_eq!(ledger.snapshot().1, 0);

    let (id, flag, body, mut observer) = reserve(root, 41, entry.reserve().unwrap()).unwrap();
    let producer = observer.prepare_retirement();
    body.reject_offer();
    complete(id, i32::MAX);
    drop((flag, body));
    producer.after_worker_retired(None, WorkerExit::HardFailure);
    assert_eq!(observer.wait_retired(41, Duration::ZERO), Ok(i32::MAX));
    assert_eq!(ledger.snapshot().1, 0);

    let (id, flag, body, mut observer) =
        reserve_width(root, 41, ResultWidth::I64, entry.reserve().unwrap()).unwrap();
    let producer = observer.prepare_retirement();
    let pending = observer.subscribe_width(41, ResultWidth::I64).unwrap();
    body.reject_offer(); // No OS worker in this deterministic retirement test.
    flag.requested.store(true, Ordering::SeqCst);
    assert!(producer.complete(id, i64::MIN));
    drop((flag, body));
    producer.after_worker_retired(None, WorkerExit::HardFailure);
    assert_eq!(pending.wait_on_root_int64(Duration::ZERO), Err("E_TYPED_TASK_CANCELLED"));
    assert_eq!(ledger.snapshot().1, 0);
}
