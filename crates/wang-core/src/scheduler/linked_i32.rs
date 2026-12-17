//! Sole fixed FIFO for an exact checked linked Int32 root; no live VM parks.
use super::{Scheduler, State, Work};
#[cfg(test)]
use super::OwnedScheduler;
use super::ordinary_ownership::{Authority, BodyReceipt, QueueObservation, Reservation};
use crate::builtins::{TaskCancellation, typed_result::{self, Observer, RetirementProducer, RootThread, StockLinkedSlot, WorkerExit}};
use crate::checker::CheckedProject;
use crate::host::StdHost;
use crate::interp::Vm;
use crate::ir::CheckedLinkedI32Root;
use std::sync::{Arc, Weak};
#[cfg(test)]
use std::sync::mpsc;
use std::sync::atomic::Ordering;
use std::panic::{AssertUnwindSafe, catch_unwind};

pub(crate) use typed_result::StockLinkedExit as Exit;

/// Real linked worker custody, produced only by this queue's active turn.
pub(crate) struct TurnPermit {
    queue: Arc<Scheduler>,
    owner: Authority,
    id: i64,
    flag: Arc<TaskCancellation>,
    retired: Option<i32>,
}
impl TurnPermit {
    pub(crate) fn into_parts(self) -> (Arc<Scheduler>, Authority, i64, Arc<TaskCancellation>, Option<i32>) {
        (self.queue, self.owner, self.id, self.flag, self.retired)
    }
}

pub(crate) struct Plan(Weak<CheckedProject>);
impl Plan {
    pub(crate) fn bind(project: &Arc<CheckedProject>, proof: &CheckedLinkedI32Root<'_>) -> Option<Self> {
        proof.matches(project).then(|| Self(Arc::downgrade(project)))
    }
    pub(crate) fn checked<'p>(&self, project: &'p Arc<CheckedProject>) -> Option<CheckedLinkedI32Root<'p>> {
        if !Weak::ptr_eq(&self.0, &Arc::downgrade(project)) { return None; }
        CheckedLinkedI32Root::checked(project)
    }
}

struct Pending(Arc<State>);
impl Pending {
    fn charge(queue: &Scheduler) -> Option<Self> {
        let state = queue.state.clone();
        state.pending.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_add(1)).ok()?;
        Some(Self(state))
    }
}
impl Drop for Pending {
    fn drop(&mut self) { self.0.finish_one(); }
}

impl Scheduler {
    pub(crate) fn is_linked_fixed(&self) -> bool { self.state.fixed_admission.is_some() }

    fn send_fixed(&self, work: Work) -> Result<(), Work> {
        let observation = match &work {
            Work::LinkedStock(turn) => match turn.observe_queue() {
                Some(observation) => Some(observation),
                None => return Err(work),
            },
            #[cfg(test)]
            Work::Probe(_) => None,
            _ => return Err(work),
        };
        let Some(gate) = &self.state.fixed_admission else { return Err(work); };
        let Ok(open) = gate.lock() else { return Err(work); };
        if !*open { return Err(work); }
        let sent = {
            let Ok(pool) = self.pool.lock() else { return Err(work); };
            match pool.sender.as_ref() {
                Some(sender) if pool.threads.len() == 1 => sender.send(work).map_err(|failure| failure.0),
                _ => Err(work),
            }
        };
        if sent.is_ok() {
            // Both the receive turn and the stop/drain fence the fixed gate.
            // No pool lock is held while changing the original offered row.
            if let Some(observation) = observation { observation.accepted(); }
        }
        drop(open);
        sent
    }

    pub(crate) fn submit_linked_i32(
        self: &Arc<Self>, program: Arc<CheckedProject>, plan: Plan, word: i32,
        root: RootThread, reserved: Reservation,
    ) -> Option<Observer> {
        self.submit_linked_impl(program, plan, word, root, reserved, #[cfg(test)] None)
    }

    fn submit_linked_impl(
        self: &Arc<Self>, program: Arc<CheckedProject>, plan: Plan, word: i32,
        root: RootThread, reserved: Reservation, #[cfg(test)] fault: Option<Fault>,
    ) -> Option<Observer> {
        if !self.is_linked_fixed() || !root.is_current() || plan.checked(&program)?.input != word {
            return None;
        }
        let pending = Pending::charge(self)?;
        let (id, flag, body, mut observer) = typed_result::reserve(root, self.identity(), reserved)?;
        let retirement = observer.prepare_retirement_with_group(None);
        let parent = Parent { debt: Some(ParentDebt {
            program, plan, queue: Arc::downgrade(self), id, flag, body, pending, retirement, owner: None,
            #[cfg(test)]
            fault,
        }) };
        self.send_fixed(Work::LinkedStock(Box::new(Turn::Parent(parent)))).ok()?;
        Some(observer)
    }
}

struct ParentDebt {
    program: Arc<CheckedProject>,
    plan: Plan,
    queue: Weak<Scheduler>,
    id: i64,
    flag: Arc<TaskCancellation>,
    body: BodyReceipt,
    pending: Pending,
    retirement: RetirementProducer,
    owner: Option<Authority>,
    #[cfg(test)]
    fault: Option<Fault>,
}

pub(super) struct Parent { debt: Option<ParentDebt> }
impl Parent {
    fn retire(&mut self, outcome: Exit) {
        let Some(debt) = self.debt.take() else { return; };
        debt.body.reject_stock_linked_if_offered();
        debt.retirement.publish_linked_root(debt.id, outcome);
        let ParentDebt { program, plan, queue, id: _, flag, owner, pending, body, retirement,
            #[cfg(test)] fault,
        } = debt;
        drop((program, plan, queue, flag, owner));
        #[cfg(test)]
        drop(fault);
        drop(pending);
        drop(body);
        retirement.after_worker_retired(None, match outcome {
            Exit::Word(_) => WorkerExit::ValidReturn,
            Exit::Cancelled => WorkerExit::AtCancellationGate,
            Exit::Hard => WorkerExit::HardFailure,
        });
    }

    fn execute(self) {
        #[cfg(test)]
        let accepted = self.debt.as_ref().and_then(|p| p.fault.as_ref()).map(|f| f.accepted.clone());
        let mut packet = Packet { child: Child::default(), parent: self };
        let result = catch_unwind(AssertUnwindSafe(|| packet.prepare()));
        match result {
            Ok(Ok(queue)) => {
                match queue.send_fixed(Work::LinkedStock(Box::new(Turn::Child(packet)))) {
                    Ok(()) => {
                        #[cfg(test)]
                        if let Some(accepted) = accepted { accepted.store(true, Ordering::SeqCst); }
                    }
                    Err(owned) => drop(owned), // exact child and parent; no replacement debt
                }
            }
            Ok(Err(Exit::Cancelled)) => { packet.child.retire(Exit::Cancelled); packet.parent.retire(Exit::Cancelled); }
            _ => drop(packet),
        }
    }
}
impl Drop for Parent {
    fn drop(&mut self) { self.retire(Exit::Hard); }
}

#[derive(Default)]
struct Child { debt: Option<(StockLinkedSlot, BodyReceipt, Pending)> }
impl Child {
    fn retire(&mut self, outcome: Exit) -> Exit {
        let Some((slot, body, pending)) = self.debt.take() else { return Exit::Hard; };
        body.reject_stock_linked_if_offered();
        let outcome = slot.publish(outcome);
        drop(pending);
        drop(body);
        outcome
    }
}
impl Drop for Child {
    fn drop(&mut self) { self.retire(Exit::Hard); }
}

pub(super) struct Packet { child: Child, parent: Parent }
impl Packet {
    fn prepare(&mut self) -> Result<Arc<Scheduler>, Exit> {
        let parent = self.parent.debt.as_mut().ok_or(Exit::Hard)?;
        let queue = parent.queue.upgrade().ok_or(Exit::Hard)?;
        parent.plan.checked(&parent.program).ok_or(Exit::Hard)?;
        let owner = parent.body.start();
        if parent.flag.is_cancelled() { return Err(Exit::Cancelled); }
        let refused = || if parent.flag.is_cancelled() { Exit::Cancelled } else { Exit::Hard };
        let reserved = parent.body.reserve_stock_linked(&owner, &parent.flag).ok_or_else(refused)?;
        let pending = Pending::charge(&queue).ok_or(Exit::Hard)?;
        let (slot, body) = StockLinkedSlot::bind(&parent.retirement, &parent.flag, queue.identity(), reserved)
            .ok_or_else(refused)?;
        self.child.debt = Some((slot, body, pending));
        let (slot, body, _) = self.child.debt.as_mut().ok_or(Exit::Hard)?;
        slot.link(&parent.retirement, &parent.flag).ok_or_else(refused)?;
        if !parent.body.park_stock_linked(body) { return Err(refused()); }
        parent.owner = Some(owner);
        #[cfg(test)]
        if let Some(fault) = parent.fault.take() { fault.arm(&queue, parent, slot)?; }
        Ok(queue)
    }

    fn execute(mut self) {
        let Some((slot, body, _)) = self.child.debt.as_ref() else { return; };
        let child_id = slot.id();
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            let Some(parent) = self.parent.debt.as_ref() else { return Exit::Hard; };
            let Some(queue) = parent.queue.upgrade() else { return Exit::Hard; };
            Vm::<StdHost>::run_linked_i32_turn(
                &parent.program, &parent.plan, TurnPermit {
                    queue, owner: body.start(), id: child_id, flag: slot.flag(), retired: None,
                },
            )
        })).unwrap_or(Exit::Hard);
        let outcome = self.child.retire(outcome);
        let Exit::Word(word) = outcome else { self.parent.retire(outcome); return; };
        // The real child's terminal, held slot, pending and body are gone.
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            let Some(parent) = self.parent.debt.as_mut() else { return Exit::Hard; };
            if parent.flag.is_cancelled() { return Exit::Cancelled; }
            if !parent.body.resume_stock_linked(child_id) {
                return if parent.flag.is_cancelled() { Exit::Cancelled } else { Exit::Hard };
            }
            let Some(queue) = parent.queue.upgrade() else { return Exit::Hard; };
            let Some(owner) = parent.owner.take() else { return Exit::Hard; };
            Vm::<StdHost>::run_linked_i32_turn(
                &parent.program, &parent.plan, TurnPermit {
                    queue, owner, id: parent.id, flag: parent.flag.clone(), retired: Some(word),
                },
            )
        })).unwrap_or(Exit::Hard);
        self.parent.retire(outcome);
    }
}
impl Drop for Packet {
    fn drop(&mut self) {
        self.child.retire(Exit::Hard);
        self.parent.retire(Exit::Hard);
    }
}

pub(super) enum Turn { Parent(Parent), Child(Packet) }
impl Turn {
    fn observe_queue(&self) -> Option<QueueObservation> {
        match self {
            Self::Parent(parent) => Some(parent.debt.as_ref()?.body.observe_queue()),
            Self::Child(packet) => Some(packet.child.debt.as_ref()?.1.observe_queue()),
        }
    }

    pub(super) fn execute(self: Box<Self>) {
        match *self { Self::Parent(parent) => parent.execute(), Self::Child(packet) => packet.execute() }
    }
}

#[cfg(test)]
#[derive(Clone, Copy)]
enum TheCut { BeforeSend, QueuedPanic, QueuedCancel }
#[cfg(test)]
struct Witness {
    parent: i64,
    child: i64,
    root_slot: Weak<crate::builtins::TaskSlot>,
    child_slot: Weak<crate::builtins::TaskSlot>,
}
#[cfg(test)]
struct Fault {
    cut: TheCut,
    accepted: Arc<std::sync::atomic::AtomicBool>,
    observed: mpsc::SyncSender<Witness>,
    release: mpsc::Receiver<()>,
}
#[cfg(test)]
impl Fault {
    fn arm(self, queue: &Scheduler, parent: &ParentDebt, slot: &StockLinkedSlot) -> Result<(), Exit> {
        let witness = Witness {
            parent: parent.id, child: slot.id(), root_slot: parent.retirement.linked_root_weak_for_fixture(),
            child_slot: slot.weak_for_fixture(),
        };
        let cut = self.cut;
        let signal = move || {
            self.observed.try_send(witness).expect("exact linked cut");
            self.release.recv_timeout(CAP).expect("owned linked cut release");
            match cut {
                TheCut::BeforeSend | TheCut::QueuedPanic => std::panic::panic_any("owned linked cut"),
                TheCut::QueuedCancel => {},
            }
        };
        match cut {
            TheCut::BeforeSend => signal(),
            TheCut::QueuedPanic | TheCut::QueuedCancel => {
                queue.send_fixed(Work::Probe(Box::new(signal))).map_err(|_| Exit::Hard)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
const CAP: std::time::Duration = std::time::Duration::from_secs(4);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtins::TaskOutcome;
    use super::super::ordinary_ownership::{Event, Ledger};
    use crate::checker::{ExecutorProfile, ModuleUnit, check_with_stock_ordinary_branch};
    use crate::source::SourceFile;

    #[test]
    fn linked_packet_unwind_and_queued_drop_retire_child_before_parent() {
        for cut in [TheCut::BeforeSend, TheCut::QueuedPanic, TheCut::QueuedCancel] {
            let before = matches!(cut, TheCut::BeforeSend);
            let panicked_worker = matches!(cut, TheCut::QueuedPanic);
            let cancel = matches!(cut, TheCut::QueuedCancel);
            let source = SourceFile::new("main.wang", r#"
                async fn child(n: int32) -> int32 { return n + 1; }
                async fn parent(n: int32) -> int32 {
                    let owned: Task<int32> = Task.Launch(child, n);
                    let settled: int32 = await owned;
                    return settled + 1;
                }
                fn main() -> int32 {
                    let ticket: Task<int32> = Task.Launch(parent, 7);
                    let result: int32 = await ticket;
                    return result;
                }
            "#);
            let (ast, errors) = crate::parser::parse_file(source.clone());
            assert!(errors.is_empty());
            let program = Arc::new(check_with_stock_ordinary_branch(vec![ModuleUnit {
                id: 0, path: "main.wang".into(), source, ast, aliases: Default::default(),
                source_file_aliases: Default::default(), package_root: Default::default(), is_dep: false,
            }], 0, None, ExecutorProfile::FreshSourceTypedDeadline).unwrap());
            let proof = CheckedLinkedI32Root::checked(&program).unwrap();
            let plan = Plan::bind(&program, &proof).unwrap();
            let pool = OwnedScheduler::try_linked_one_worker(Arc::default()).unwrap();
            let queue = pool.0.clone();
            queue.grow();
            assert_eq!(queue.workers.load(Ordering::SeqCst), 1);
            let (scope, entry) = Ledger::fresh_cli_scope(false, None);
            let ledger = entry.fixture_linked_ledger();
            let (notice, observed) = mpsc::sync_channel(1);
            let (release, gate) = mpsc::channel();
            let root = RootThread::capture().unwrap();
            let accepted = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let watcher = queue.submit_linked_impl(program, plan, 7, root, entry.reserve().unwrap(),
                Some(Fault { cut, accepted: accepted.clone(), observed: notice, release: gate })).unwrap().subscribe(queue.identity()).unwrap();
            let w = observed.recv_timeout(CAP).expect("actual worker cut");
            assert_eq!(queue.state.pending.load(Ordering::SeqCst), 2);
            assert_eq!(accepted.load(Ordering::SeqCst), !before);
            assert!(queue.pool.lock().unwrap().sender.is_some());
            if cancel { assert!(watcher.cancel_linked_parent_fixture(root, queue.identity())); }
            release.send(()).unwrap();
            assert_eq!(watcher.wait_on_root(CAP), Err(if cancel { "E_TYPED_TASK_CANCELLED" } else { "E_TYPED_TASK_FAILED" }));
            let (reserved, active, events) = ledger.snapshot();
            assert_eq!((reserved, active, queue.state.pending.load(Ordering::SeqCst)), (0, 0, 0));
            let terminal = if cancel { TaskOutcome::Cancelled } else { TaskOutcome::Failed };
            assert_eq!(events.iter().filter(|e| **e == Event::Terminal(w.child, terminal)).count(), 1);
            assert_eq!(events.iter().filter(|e| **e == Event::Terminal(w.parent, terminal)).count(), 1);
            assert!(events.iter().position(|e| *e == Event::Retired(w.child)).unwrap()
                < events.iter().position(|e| *e == Event::Terminal(w.parent, terminal)).unwrap());
            assert_eq!(events.iter().filter(|e| **e == Event::Queued(w.child)).count(), usize::from(!before));
            assert_eq!(events.iter().filter(|e| **e == Event::Running(w.child)).count(), usize::from(cancel));
            assert_eq!(events.iter().filter(|e| **e == Event::Rejected(w.child)).count(), usize::from(before));
            assert!(queue.pool.lock().unwrap().sender.is_some(), "receiver retired without dropping root sender");
            assert_eq!(*queue.state.fixed_admission.as_ref().unwrap().lock().unwrap(), !panicked_worker);
            assert_eq!(pool.finish_already_quiet(), Some((1, usize::from(panicked_worker))));
            assert!(!typed_result::linked_index_for_fixture(w.parent) && !typed_result::linked_index_for_fixture(w.child));
            assert!(w.root_slot.upgrade().is_none() && w.child_slot.upgrade().is_none());
            drop((scope, entry));
        }
    }
}
