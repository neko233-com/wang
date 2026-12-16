//! One real parked ordinary receive per input. A channel change is only a hint:
//! the queued check rechecks the FIFO, or rearms without blocking the worker.

use super::{channel_slot, channel_state_ready, observed_task_record, wake_channel_waiters,
    ChannelSlot, ChannelState, SendValue, TaskCancellation, TaskSlot, TaskState};
use crate::interp::ordinary_receive::Delivery;
use crate::scheduler::{ordinary_ownership::{receive::{Claim, ReceiveLease}, FrameHandoffTail},
    ordinary_receive::Frame, Scheduler};
use crate::value::Obj;
use std::collections::{hash_map::Entry, HashMap};
use std::sync::{Arc, Mutex, OnceLock, Weak};

pub(super) enum Listener {
    Reserved(i64),
    Linked { registration: Weak<Registration>, epoch: u64, queued: bool },
}

// The index owns the parked frame, not either observed slot. All index
// operations take place outside slot and ledger locks.
fn parked() -> &'static Mutex<HashMap<i64, Arc<Registration>>> {
    static INDEX: OnceLock<Mutex<HashMap<i64, Arc<Registration>>>> = OnceLock::new();
    INDEX.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) struct Offer {
    input: Arc<ChannelSlot>,
    task: Arc<TaskSlot>,
    cancellation: Weak<TaskCancellation>,
    id: i64,
}

impl Offer {
    pub(crate) fn reserve(
        input: &SendValue, output: &SendValue, task_id: i64, scheduler: u64,
        cancel: &Arc<TaskCancellation>,
    ) -> Option<Self> {
        let channel = |value: &SendValue| match value {
            SendValue::Handle { name, id } if name.as_str() == Obj::CHANNEL_KEY => channel_slot(*id),
            _ => None,
        };
        let input = channel(input)?;
        let output = channel(output)?;
        let task = observed_task_record(task_id)?;
        if Arc::ptr_eq(&input, &output) || task.scheduler != scheduler {
            return None;
        }
        let active = task.active_cancellation()?;
        if !Arc::ptr_eq(&active, cancel) {
            return None;
        }
        // The actual worker/Frame already owns this Arc. Carry only its
        // authenticated identity through the offer and queued check, never a
        // new cancellation owner that can outlive frame retirement.
        let cancellation = Arc::downgrade(&active);
        drop(active);
        {
            let mut state = input.state.lock().expect("receive offer channel");
            if state.receive_listener.is_some() || channel_state_ready(&state) {
                return None;
            }
            state.receive_listener = Some(Listener::Reserved(task_id));
        }
        Some(Self { input, task, cancellation, id: task_id })
    }

    pub(crate) fn install(self, lease: ReceiveLease, scheduler: Arc<Scheduler>, frame: Frame) {
        let registration = Arc::new(Registration {
            input: self.input.clone(), task: self.task.clone(), id: self.id, lease, scheduler,
            cancellation: self.cancellation.clone(), frame: Mutex::new(Some(frame)),
        });
        let new = {
            let mut index = parked().lock().expect("ordinary receive index");
            match index.entry(self.id) {
                Entry::Vacant(entry) => { entry.insert(registration.clone()); true }
                Entry::Occupied(_) => false,
            }
        };
        assert!(new, "only one registration per real ordinary worker");
        let armed = {
            let mut input = self.input.state.lock().expect("receive registration channel");
            let mut task = self.task.state.lock().expect("receive registration task");
            let mut gate = registration.lease.lock();
            assert!(matches!(input.receive_listener.as_ref(), Some(Listener::Reserved(id)) if *id == self.id));
            assert!(task.receive_waiter.is_none());
            if gate.closing() || !registration.can_deliver(&task) {
                false
            } else {
                gate.arm(Arc::downgrade(&registration));
                input.receive_listener = Some(Listener::Linked {
                    registration: Arc::downgrade(&registration), epoch: 0, queued: false,
                });
                task.receive_waiter = Some(Arc::downgrade(&registration));
                true
            }
        };
        if armed {
            // Includes any publish that raced the reserved-but-unlinked gap.
            wake(&self.input);
        } else {
            drop(self);
            registration.finish(None, false);
        }
    }
}

impl Drop for Offer {
    fn drop(&mut self) {
        let mut state = self.input.state.lock().expect("receive reservation release");
        if matches!(state.receive_listener.as_ref(), Some(Listener::Reserved(id)) if *id == self.id) {
            state.receive_listener = None;
        }
    }
}

pub(crate) struct Registration {
    input: Arc<ChannelSlot>,
    task: Arc<TaskSlot>,
    cancellation: Weak<TaskCancellation>,
    id: i64,
    lease: ReceiveLease,
    scheduler: Arc<Scheduler>,
    frame: Mutex<Option<Frame>>,
}

pub(super) fn is_armed(state: &ChannelState) -> bool {
    matches!(state.receive_listener.as_ref(), Some(Listener::Linked { queued: false, .. }))
}

pub(super) fn wake(channel: &Arc<ChannelSlot>) {
    let mut state = channel.state.lock().expect("receive wake channel");
    if !channel_state_ready(&state) { return; }
    let Some(Listener::Linked { registration, epoch, queued }) = state.receive_listener.as_mut()
        else { return };
    if *queued { return; }
    let Some(registration) = registration.upgrade() else { return };
    let tail = registration.lease.lock().queue(*epoch);
    let epoch = *epoch;
    if tail.is_some() { *queued = true; }
    drop(state);
    if let Some(tail) = tail {
        // No scheduler-pool lock is nested with the slot or ledger gate.
        let scheduler = registration.scheduler.clone();
        scheduler.enqueue_ordinary_receive(Check { registration, epoch, tail });
    }
}

pub(crate) struct Check {
    registration: Arc<Registration>,
    epoch: u64,
    // Remains live even when cancellation removed the frame before this hint.
    tail: FrameHandoffTail,
}

impl Check {
    pub(crate) fn execute(self) {
        #[cfg(test)]
        self.registration.lease.pause_check();
        let epoch = self.epoch;
        self.finish(Action::Check(epoch));
    }

    pub(crate) fn reject(self) {
        let epoch = self.epoch;
        self.finish(Action::Reject(epoch));
    }

    fn finish(self, action: Action) {
        let Self { registration, epoch: _, tail } = self;
        let claim = registration.pick(action);
        drop(registration);
        drop(claim);
        drop(tail);
    }
}

#[derive(Clone, Copy)]
enum Action {
    Check(u64),
    Cancel,
    Reject(u64),
}

impl Registration {
    // The caller already holds the receiving task's gate. A terminal or
    // mismatched receipt cannot authorize a FIFO change. Do not lock the
    // task again or upgrade a weak pointer after validating the slot.
    fn can_deliver(&self, task: &TaskState) -> bool {
        task.active_cancel.as_deref().is_some_and(|active| {
            std::ptr::eq(active, self.cancellation.as_ptr()) && !active.is_cancelled()
        })
    }

    pub(crate) fn cancel(self: Arc<Self>) {
        let claim = self.pick(Action::Cancel);
        drop(self);
        drop(claim);
    }

    fn pick(&self, action: Action) -> Option<FrameHandoffTail> {
        let (claim, delivery, popped, links, tail) = {
            let mut input = self.input.state.lock().expect("receive claim channel");
            let Some(Listener::Linked { registration, epoch, queued }) = input.receive_listener.as_ref()
                else { return None };
            if !std::ptr::eq(registration.as_ptr(), self) { return None; }
            let epoch = *epoch;
            match action {
                Action::Check(expected) | Action::Reject(expected) if !*queued || expected != epoch => return None,
                _ => {}
            }

            // Channel -> receiving TaskSlot -> ledger. Public Task.Cancel
            // publishes under the second lock; root close under the third.
            let mut task = self.task.state.lock().expect("receive claim task");
            let mut gate = self.lease.lock();
            let cancelled = gate.closing() || !self.can_deliver(&task);
            let (claim, delivery) = if cancelled {
                (Claim::Cancelled, None)
            } else {
                match action {
                    Action::Cancel => return None,
                    Action::Reject(_) => (Claim::Rejected, None),
                    Action::Check(_) => match input.queue.front() {
                        Some(SendValue::Int(word)) => (Claim::Value, Some(Delivery::Value(*word))),
                        Some(_) => (Claim::Invalid, Some(Delivery::Invalid)),
                        None if input.closed => (Claim::Closed, Some(Delivery::Closed)),
                        None => {
                            let next = epoch.checked_add(1).expect("ordinary receive epoch bound");
                            gate.rearm(epoch, next);
                            let Some(Listener::Linked { epoch, queued, .. }) = input.receive_listener.as_mut()
                                else { unreachable!("exact linked receive rearm") };
                            *epoch = next;
                            *queued = false;
                            return None; // a competing receiver took the hint's item
                        }
                    },
                }
            };
            let (tail, root_link) = gate.claim(epoch, claim);
            let popped = if claim == Claim::Value {
                input.queue.pop_front()
            } else {
                None
            };
            let channel_link = input.receive_listener.take();
            assert!(task.receive_waiter.as_ref().is_some_and(|link| std::ptr::eq(link.as_ptr(), self)));
            let task_link = task.receive_waiter.take();
            (claim, delivery, popped, (channel_link, task_link, root_link), tail)
        };
        drop(links);
        if popped.is_some() {
            self.input.ready.notify_all();
            wake_channel_waiters();
        }
        drop(popped);
        self.finish(delivery, claim == Claim::Rejected);
        Some(tail)
    }

    fn finish(&self, delivery: Option<Delivery>, failed_dispatch: bool) {
        let old = {
            let mut index = parked().lock().expect("ordinary receive index");
            if index.get(&self.id).is_some_and(|link| std::ptr::eq(Arc::as_ptr(link), self)) {
                index.remove(&self.id)
            } else {
                None
            }
        };
        assert!(old.is_some(), "retiring exact parked receive");
        drop(old);
        let frame = self.frame.lock().expect("ordinary receive frame").take()
            .expect("one validated claim of ordinary receive");
        frame.finish(delivery, failed_dispatch);
    }
}

#[cfg(test)]
pub(crate) fn probe(task: i64) -> Option<Weak<Registration>> {
    parked().lock().expect("ordinary receive index").get(&task).map(Arc::downgrade)
}

#[cfg(test)]
pub(crate) fn probe_links(
    input: &crate::Value, task_id: i64, exact: &Weak<Registration>,
) -> Option<(Option<bool>, Option<bool>)> {
    let input = channel_slot(super::handle_id(input, Obj::CHANNEL_KEY)?)?;
    let waiter = observed_task_record(task_id)?;
    let input = input.state.lock().expect("probe receive input");
    let waiter = waiter.state.lock().expect("probe receive task");
    let armed = input.receive_listener.as_ref().map(|link| {
        matches!(link, Listener::Linked { registration, epoch: 0, queued: false }
            if Weak::ptr_eq(registration, exact))
    });
    let task = waiter.receive_waiter.as_ref().map(|link| Weak::ptr_eq(link, exact));
    Some((armed, task))
}
