//! Private deadline ownership. An entry leaves the queue exactly once, for
//! delivery or cancellation. It carries one linear ticket supplied by the
//! caller, never a worker lease or a user callable.

use crate::ir::DeadlineFailure;

use std::{
    sync::{Arc, Condvar, Mutex},
    thread,
    time::Instant,
};

const MAX_PENDING: usize = 256;

// Staged private adapter; no typed source/backend route admits deadlines yet.
#[allow(dead_code)]
pub(crate) mod owned;

pub(crate) trait DeadlineTicket: Send + 'static {
    type Retirement: Send + 'static;

    fn cancelled(&self) -> bool;

    /// Publish this item outside the service gate. If supplied, the
    /// retirement receipt must outlive this item's active-count decrement.
    fn finish(self) -> Option<Self::Retirement>;
}

struct Deadline<T, K = Instant> {
    at: K,
    ticket: T,
}

struct Deadlines<T, K = Instant> {
    queue: Vec<Deadline<T, K>>,
}

impl<T, K: Copy + Ord> Deadlines<T, K> {
    fn add(&mut self, at: K, ticket: T) -> bool {
        let index = self.queue.partition_point(|deadline| deadline.at <= at);
        self.queue.insert(index, Deadline { at, ticket });
        index == 0
    }

    fn next(&self) -> Option<K> {
        self.queue.first().map(|entry| entry.at)
    }

    fn pop_due(&mut self, now: K) -> Option<T> {
        self.next().filter(|head| *head <= now)?;
        Some(self.queue.remove(0).ticket)
    }

    fn pop_cancelled(&mut self, cancelled: impl Fn(&T) -> bool) -> Option<T> {
        let index = self
            .queue
            .iter()
            .position(|entry| cancelled(&entry.ticket))?;
        Some(self.queue.remove(index).ticket)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Admission {
    Ordinary,
    OwnedUnused,
    OwnedUsed,
    OwnedSealed,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    OrdinarySealed,
}

struct State<T> {
    admission: Admission,
    deadlines: Deadlines<T>,
    running: bool,
    thread: Option<thread::JoinHandle<()>>,
    #[cfg(test)]
    sleeping_on: Option<Instant>,
    #[cfg(test)]
    retirement_fence: Option<RetirementFence>,
    #[cfg(all(test, windows, target_arch = "x86_64"))]
    owned_idle_exit: Option<(
        std::sync::mpsc::Sender<thread::ThreadId>,
        std::sync::mpsc::Receiver<()>,
    )>,
    // A reactor may own a ticket after it is unlinked and before publishing
    // terminal outcome. It still counts against the service admission cap.
    active: usize,
}

pub(crate) struct TimerQueue<T> {
    state: Mutex<State<T>>,
    changed: Condvar,
}

#[cfg(test)]
pub(crate) struct RetirementProbe {
    pub(crate) terminal: std::sync::mpsc::Receiver<usize>,
    pub(crate) release: std::sync::mpsc::Sender<()>,
    pub(crate) retired: std::sync::mpsc::Receiver<usize>,
}

#[cfg(test)]
struct RetirementFence {
    terminal: std::sync::mpsc::Sender<usize>,
    release: std::sync::mpsc::Receiver<()>,
    retired: std::sync::mpsc::Sender<usize>,
}

impl<T: DeadlineTicket> TimerQueue<T> {
    pub(crate) fn new() -> Arc<Self> {
        Self::new_with_admission(Admission::Ordinary)
    }

    fn new_with_admission(admission: Admission) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                admission,
                deadlines: Deadlines { queue: Vec::new() },
                running: false,
                thread: None,
                #[cfg(test)]
                sleeping_on: None,
                #[cfg(test)]
                retirement_fence: None,
                #[cfg(all(test, windows, target_arch = "x86_64"))]
                owned_idle_exit: None,
                active: 0,
            }),
            changed: Condvar::new(),
        })
    }

    /// On thread creation/admission failure, ownership has not been published.
    /// The caller still owns the ticket it supplied and must finish its record.
    pub(crate) fn register(
        self: &Arc<Self>,
        at: Instant,
        ticket: T,
    ) -> Result<(), (T, DeadlineFailure)> {
        let state = self.state.lock().expect("deadline queue poisoned");
        self.register_locked(state, at, ticket)
    }

    fn register_locked(
        self: &Arc<Self>,
        mut state: std::sync::MutexGuard<'_, State<T>>,
        at: Instant,
        ticket: T,
    ) -> Result<(), (T, DeadlineFailure)> {
        match state.admission {
            Admission::Ordinary => {}
            Admission::OwnedUnused if !state.running && state.thread.is_none() => {
                state.admission = Admission::OwnedUsed;
            }
            _ => return Err((ticket, DeadlineFailure::ServiceUnavailable)),
        }
        if state.active == MAX_PENDING {
            return Err((ticket, DeadlineFailure::Capacity));
        }
        if !state.running {
            // Hold the gate until the first entry is linked, so the new
            // service cannot observe an empty queue and leave early.
            // An idle reactor has released this gate permanently. Join
            // that generation here before allowing another OS thread.
            if let Some(previous) = state.thread.take() {
                previous.join().expect("deadline reactor panicked");
            }
            state.running = true;
            let reactor = self.clone();
            match thread::Builder::new()
                .name("wang-deadlines".into())
                .spawn(move || reactor.run())
            {
                Ok(thread) => state.thread = Some(thread),
                Err(_) => {
                    state.running = false;
                    return Err((ticket, DeadlineFailure::ServiceUnavailable));
                }
            }
        }
        // A parent's cancellation may already have sent its notification
        // before this ticket was linked. A cancelled tail must also wake
        // the reactor, even when it leaves an unrelated head unchanged.
        let cancelled = ticket.cancelled();
        let changed = state.deadlines.add(at, ticket);
        state.active += 1;
        if changed || cancelled {
            self.changed.notify_all();
        }
        Ok(())
    }

    /// Flags are published before this call. Locking the same gate as the
    /// waiter prevents a cancel/rearm notification from being lost.
    pub(crate) fn cancellation_changed(&self) {
        let _state = self.state.lock().expect("deadline queue poisoned");
        self.changed.notify_all();
    }

    pub(crate) fn wait_idle(&self) {
        let state = self.state.lock().expect("deadline queue poisoned");
        let mut state = self
            .changed
            .wait_while(state, |state| state.running)
            .expect("deadline queue poisoned");
        if let Some(thread) = state.thread.take() {
            thread.join().expect("deadline reactor panicked");
        }
    }

    #[cfg(test)]
    pub(crate) fn probe_retirement(&self) -> RetirementProbe {
        let mut state = self.state.lock().expect("deadline queue poisoned");
        assert!(state.retirement_fence.is_none());
        let (terminal, terminal_seen) = std::sync::mpsc::channel();
        let (release, proceed) = std::sync::mpsc::channel();
        let (retired, retirement_seen) = std::sync::mpsc::channel();
        state.retirement_fence = Some(RetirementFence { terminal, release: proceed, retired });
        RetirementProbe { terminal: terminal_seen, release, retired: retirement_seen }
    }

    fn run(&self) {
        let mut state = self.state.lock().expect("deadline queue poisoned");
        loop {
            let ticket = state
                .deadlines
                .pop_cancelled(DeadlineTicket::cancelled)
                .or_else(|| state.deadlines.pop_due(Instant::now()));
            if let Some(ticket) = ticket {
                drop(state);
                // Never hold the service gate when publishing terminal Task
                // state or dispatching waiters into the existing scheduler.
                let retirement = ticket.finish();
                state = self.state.lock().expect("deadline queue poisoned");
                #[cfg(test)]
                let fence = retirement.as_ref().and_then(|_| state.retirement_fence.take());
                #[cfg(test)]
                if let Some(fence) = &fence {
                    let active = state.active;
                    drop(state);
                    if fence.terminal.send(active).is_ok() {
                        let _ = fence.release.recv_timeout(std::time::Duration::from_secs(5));
                    }
                    state = self.state.lock().expect("deadline queue poisoned");
                }
                state.active -= 1;
                if let Some(receipt) = retirement {
                    #[cfg(test)]
                    let active = state.active;
                    // Never acquire the ownership ledger under the timer
                    // gate. This reactor still owns this service generation.
                    drop(state);
                    drop(receipt);
                    #[cfg(test)]
                    if let Some(fence) = fence {
                        let _ = fence.retired.send(active);
                    }
                    state = self.state.lock().expect("deadline queue poisoned");
                }
                continue;
            }
            let Some(next) = state.deadlines.next() else {
                debug_assert_eq!(state.active, 0);
                state.running = false;
                self.changed.notify_all();
                #[cfg(all(test, windows, target_arch = "x86_64"))]
                if let Some((idle, release)) = state.owned_idle_exit.take() {
                    drop(state);
                    if idle.send(thread::current().id()).is_ok() {
                        let _ = release.recv_timeout(std::time::Duration::from_secs(5));
                    }
                }
                return;
            };
            // Idle waiters share this Condvar. Register/cancel notifies all
            // so none can consume the earliest-head notification.
            #[cfg(test)]
            {
                state.sleeping_on = Some(next);
            }
            state = self
                .changed
                .wait_timeout(state, next.saturating_duration_since(Instant::now()))
                .expect("deadline queue poisoned")
                .0;
            #[cfg(test)]
            {
                state.sleeping_on = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc::{self, Sender},
        },
        time::Duration,
    };

    #[test]
    fn authored_deadline_order_uses_fifo_ties_and_cancel_claims_once() {
        let mut deadlines = Deadlines { queue: Vec::new() };
        assert!(deadlines.add(30, "late"));
        assert!(deadlines.add(10, "first eligible"));
        assert!(!deadlines.add(10, "second eligible"));
        assert!(!deadlines.add(20, "cancelled in middle"));
        assert_eq!(deadlines.next(), Some(10));
        assert_eq!(deadlines.pop_due(9), None);
        assert_eq!(
            deadlines.pop_cancelled(|t| *t == "cancelled in middle"),
            Some("cancelled in middle")
        );
        assert_eq!(
            deadlines.pop_cancelled(|t| *t == "cancelled in middle"),
            None
        );
        assert_eq!(deadlines.pop_due(10), Some("first eligible"));
        assert_eq!(deadlines.pop_due(10), Some("second eligible"));
        assert_eq!(deadlines.pop_due(10), None);
        assert_eq!(deadlines.pop_due(30), Some("late"));
        assert_eq!(deadlines.next(), None);
    }

    #[derive(Debug)]
    struct Ticket {
        id: usize,
        flag: Arc<AtomicBool>,
        done: Sender<(usize, bool, thread::ThreadId)>,
    }

    impl DeadlineTicket for Ticket {
        type Retirement = ();

        fn cancelled(&self) -> bool {
            self.flag.load(Ordering::SeqCst)
        }
        fn finish(self) -> Option<Self::Retirement> {
            self.done
                .send((self.id, self.cancelled(), thread::current().id()))
                .unwrap();
            None
        }
    }

    #[test]
    fn one_reactor_preempts_later_head_cancels_and_restarts_after_idle() {
        const TIMEOUT: Duration = Duration::from_secs(5);
        let queue = TimerQueue::<Ticket>::new();
        let (send, done) = mpsc::channel();
        let held = Arc::new(AtomicBool::new(false));
        let later = Instant::now() + Duration::from_secs(60);
        for id in 0..32 {
            queue
                .register(
                    later,
                    Ticket {
                        id,
                        flag: Arc::clone(&held),
                        done: send.clone(),
                    },
                )
                .unwrap();
        }
        let now = Instant::now();
        for id in 32..34 {
            queue
                .register(
                    now,
                    Ticket {
                        id,
                        flag: Arc::default(),
                        done: send.clone(),
                    },
                )
                .unwrap();
        }
        let (id, cancelled, reactor) = done.recv_timeout(TIMEOUT).unwrap();
        assert_eq!((id, cancelled), (32, false));
        assert_ne!(reactor, thread::current().id());
        assert_eq!(done.recv_timeout(TIMEOUT).unwrap(), (33, false, reactor));
        let bound = Instant::now() + TIMEOUT;
        while queue.state.lock().unwrap().sleeping_on != Some(later) {
            assert!(
                Instant::now() < bound,
                "reactor never reached its far-future wait"
            );
            thread::yield_now();
        }
        // The parent cancellation happened before this dormant child was
        // linked; no subsequent cancellation pulse can rescue it.
        queue
            .register(
                later + Duration::from_millis(1),
                Ticket {
                    id: 35,
                    flag: Arc::new(AtomicBool::new(true)),
                    done: send.clone(),
                },
            )
            .unwrap();
        assert_eq!(done.recv_timeout(TIMEOUT).unwrap(), (35, true, reactor));
        held.store(true, Ordering::SeqCst);
        queue.cancellation_changed();
        // The reactor can have scanned the first entries when the shared
        // cancellation flag flips. Every ticket completes once on this
        // reactor; FIFO ties are a deadline-order guarantee, not a
        // guarantee about which concurrent cancellation is noticed first.
        let mut seen = [false; 32];
        for _ in 0..seen.len() {
            let (id, cancelled, which) = done.recv_timeout(TIMEOUT).unwrap();
            assert!(cancelled);
            assert_eq!(which, reactor);
            let slot = seen.get_mut(id).expect("unexpected cancelled ticket");
            assert!(!*slot, "duplicate cancelled ticket {id}");
            *slot = true;
        }
        assert!(seen.into_iter().all(|ticket| ticket));
        queue.wait_idle();
        assert_eq!(queue.state.lock().unwrap().active, 0);
        queue
            .register(
                Instant::now(),
                Ticket {
                    id: 34,
                    flag: Arc::default(),
                    done: send,
                },
            )
            .unwrap();
        let (id, cancelled, next) = done.recv_timeout(TIMEOUT).unwrap();
        assert_eq!((id, cancelled), (34, false));
        assert_ne!(reactor, next);
        queue.wait_idle();
    }
}
