//! Native M:N coroutine scheduler.
//!
//! `go` creates a logical task. A fixed pool of OS worker threads (sized to
//! the machine's available parallelism) pulls tasks from one FIFO queue. This
//! is deliberately not a 1:1 `std::thread::spawn` per coroutine: a program can
//! create many more coroutines than cores without creating one OS thread each.
//!
//! The current execution model is run-to-completion. A task that blocks inside
//! a host call (for example `time.sleep_ms`) occupies its worker until the call
//! returns. Wasm uses a separate single-thread FIFO queue in `interp.rs`.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{mpsc, Arc, Condvar, Mutex};

#[cfg(not(target_arch = "wasm32"))]
use crate::checker::CheckedProject;
#[cfg(not(target_arch = "wasm32"))]
use crate::host::StdHost;
#[cfg(not(target_arch = "wasm32"))]
use crate::interp::{SendValue, Vm};

#[cfg(not(target_arch = "wasm32"))]
mod invocation;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use invocation::{Admission, RootInvocation};

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod root_quiescence_timers;
#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod root_quiescence_frames;

#[cfg(not(target_arch = "wasm32"))]
struct State {
    pending: AtomicUsize,
    lock: Mutex<()>,
    done: Condvar,
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct Scheduler {
    pub(crate) fs_grants: Arc<crate::builtins::FsGrants>,
    tx: mpsc::Sender<Work>,
    rx: Arc<Mutex<mpsc::Receiver<Work>>>,
    state: Arc<State>,
    parallelism: usize,
    workers: AtomicUsize,
    resumable: AtomicUsize,
    identity: u64,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    timers: std::sync::OnceLock<Arc<TimerQueue>>,
    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    local_io: std::sync::OnceLock<Arc<LocalIoService>>,
}

#[cfg(not(target_arch = "wasm32"))]
enum Work {
    Ordinary(Job),
    Resumed(Box<ResumeJob>, ResumeDelivery),
    #[cfg(test)]
    Probe(Box<dyn FnOnce() + Send>),
}

#[cfg(not(target_arch = "wasm32"))]
struct Job {
    scheduler: Arc<Scheduler>,
    program: Arc<CheckedProject>,
    module: usize,
    name: String,
    args: Vec<SendValue>,
    cancel: Option<Arc<crate::builtins::TaskCancellation>>,
    task_id: Option<i64>,
    fallible: bool,
    scope: Option<crate::interp::JobPermit>,
    ticket: FinishGuard,
    admission: Option<Admission>,
}

#[cfg(not(target_arch = "wasm32"))]
enum ResumeDelivery {
    Start,
    Ready(crate::builtins::ResumeJoin),
}

#[cfg(not(target_arch = "wasm32"))]
mod child_snapshot;
#[cfg(not(target_arch = "wasm32"))]
mod serial;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use serial::SerialLease;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use child_snapshot::ChildSnapshot;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) enum ResumeStep {
    Deadline(i64),
    ChildI32 { module: usize, name: String, argument: i32, snapshot: ChildSnapshot },
    NextChild { to: crate::ir::ResumePc, module: usize, name: String, argument: i32, snapshot: ChildSnapshot },
    CompleteI32(i32),
    Await(Option<crate::ir::ResumePc>),
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct ResumeJob {
    // Drop captures before publishing terminal outcome. The ticket remains
    // owned until even the terminal delivery (and its wakeups) has finished.
    captures: [Option<SendValue>; crate::ir::RESUME_SLOTS],
    permit: Option<crate::interp::ResumePermit>,
    serial: Option<Box<SerialLease>>,
    program: Arc<CheckedProject>,
    module: usize,
    name: String,
    pc: crate::ir::ResumePc,
    repeat_budget: i64,
    targets: [Option<Arc<crate::builtins::TaskSlot>>; crate::ir::RESUME_SLOTS],
    spills: [Option<SendValue>; crate::ir::RESUME_SPILLS],
    #[cfg(test)]
    after_step: Option<(usize, mpsc::Sender<()>, mpsc::Receiver<()>)>,
    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    after_owned_deadline: Option<mpsc::Sender<i64>>,
    id: i64,
    cancel: Arc<crate::builtins::TaskCancellation>,
    ticket: FinishGuard,
    // One move-only guard through *all* epochs, including queue and rearm gaps.
    admission: Option<Admission>,
}

#[cfg(not(target_arch = "wasm32"))]
impl ResumeJob {
    pub(crate) fn attach_invocation(&mut self, mut admission: Admission) {
        assert!(self.admission.is_none(), "duplicate frame admission");
        admission.bind_frame(self.id, &self.cancel);
        self.admission = Some(admission);
    }

    // None is reserved for the original domain-free path. A sealed
    // invocation never falls back to an unowned child or producer.
    fn reserve_child(&self) -> Result<Option<Admission>, ()> {
        self.admission.as_ref().map(|parent| parent.owner().reserve().ok_or(())).transpose()
    }

    pub(crate) fn awaits_unit(&self) -> bool {
        self.program.continuation(&format!("m{}::{}", self.module, self.name))
            .is_some_and(|plan| plan.unit_site(self.pc).is_some())
    }

    pub(crate) fn ready(mut self: Box<Self>, target: &std::sync::Weak<crate::builtins::TaskSlot>, value: crate::builtins::ResumeJoin) {
        if self.serial.as_mut().is_some_and(|lease| !lease.claim(target, value, &self.cancel)) {
            self.discard(true);
            return;
        }
        self.enqueue(ResumeDelivery::Ready(value));
    }

    pub(crate) fn begin(self: Box<Self>) {
        self.enqueue(ResumeDelivery::Start);
    }

    fn enqueue(self: Box<Self>, delivery: ResumeDelivery) {
        let scheduler = self.ticket.0.clone();
        scheduler.enqueue(Work::Resumed(self, delivery));
    }

    pub(crate) fn discard(self: Box<Self>, failed: bool) {
        self.finish(if failed { Err(()) } else { Ok(None) });
    }

    fn finish(mut self: Box<Self>, result: Result<Option<i32>, ()>) {
        // Both CompleteI32 and discard retire the same admission. If a
        // descendant still holds the terminal edge, its own admission
        // spans the subsequent propagation to this parent and its waiters.
        let admission = self.admission.take();
        self.finish_frame(result);
        drop(admission);
    }

    fn finish_frame(self: Box<Self>, result: Result<Option<i32>, ()>) {
        drop(self.permit);
        drop(self.serial);
        drop(self.captures);
        drop(self.spills);
        drop(self.targets);
        let mut ticket = self.ticket;
        ticket.release_slot();
        match result {
            Ok(Some(value)) => crate::builtins::task_finish_i32(self.id, value),
            Ok(None) => crate::builtins::task_finish(self.id),
            Err(()) => {
                crate::builtins::task_mark_failed(self.id);
                crate::builtins::task_finish(self.id);
            }
        }
        drop(ticket);
    }

    fn await_produced(self: Box<Self>, id: i64) {
        let value = crate::builtins::task_object(id);
        let scheduler = self.ticket.0.identity();
        match crate::builtins::resume_target(&value, scheduler, self.module, crate::Span::default()) {
            Ok(target) => crate::builtins::register_resume(target, self.id, self),
            Err(_) => self.discard(true),
        }
    }

    fn execute(mut self: Box<Self>, delivery: ResumeDelivery, index: usize) {
        if self.cancel.is_cancelled() {
            self.discard(false);
            return;
        }
        if self.serial.is_some() && matches!(&delivery, ResumeDelivery::Start) {
            self.discard(true);
            return;
        }
        #[cfg(test)]
        let step = match &delivery {
            ResumeDelivery::Start => 0,
            ResumeDelivery::Ready(_) => self.pc.number(),
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut vm = Vm::<StdHost>::new(StdHost::new());
            vm.attach_scheduler(self.ticket.0.clone());
            vm.mark_worker();
            vm.set_profiler_tag(format!("worker-{index}"));
            vm.enter_task(Some(self.id), self.cancel.clone());
            vm.set_fallible_task(true);
            if let Some(ticket) = &self.admission {
                vm.inherit_root(ticket.owner());
                vm.check_owned_graph(&self.program)?;
            }
            vm.load_resume_project(self.program.clone());
            if let Some(permit) = self.permit.take() { permit.install(&mut vm); }
            match delivery {
                ResumeDelivery::Start => {
                    let result = vm.run_resume_start(self.module, &self.name, &self.captures);
                    if crate::ir::TYPED_ASYNC_ENABLED && matches!(&result, Ok(ResumeStep::Deadline(_))) {
                        // Only the scoped local producer has a grant. Carry the
                        // same one back on its own frame, never on the timer.
                        if let Some(grant) = vm.take_deadline_grant() {
                            self.permit = Some(grant);
                        }
                    }
                    result
                }
                ResumeDelivery::Ready(value) => vm.advance_resume_step(
                    self.module, &self.name, self.pc, value, &self.captures, &mut self.spills,
                    self.serial.as_deref_mut(),
                ).map(|next| {
                    // The selected arm and its common tail remain the same
                    // invocation; transfer its grant before parking again.
                    if matches!(&next, ResumeStep::Await(Some(_))) {
                        self.permit = vm.take_select_grant();
                    }
                    next
                }),
            }
        }));
        #[cfg(test)]
        if result.as_ref().is_ok_and(|outcome| outcome.is_ok())
            && self
                .after_step
                .as_ref()
                .is_some_and(|(pc, ..)| *pc == step)
        {
            let (_, arrived, release) = self.after_step.take().unwrap();
            arrived.send(()).expect("test observer alive");
            release
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("release test probe");
        }
        match result {
            Ok(Ok(ResumeStep::Deadline(delay))) => {
                #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
                {
                    // The producer can outlive this frame's body. It must
                    // independently enroll before publishing a child link.
                    let Ok(admission) = self.reserve_child() else {
                        let failed = !self.cancel.is_cancelled();
                        self.discard(failed);
                        return;
                    };
                    if self.cancel.is_cancelled() {
                        drop(admission);
                        self.discard(false);
                        return;
                    }
                    let scheduler = self.ticket.0.clone();
                    let produced = scheduler.produce_deadline(Some(self.id), delay, admission);
                    #[cfg(test)]
                    if matches!(self.permit, Some(crate::interp::ResumePermit::Deadline(_))) {
                        if let Some(sender) = self.after_owned_deadline.take() {
                            let _ = sender.send(produced);
                        }
                    }
                    self.await_produced(produced);
                }
                #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
                { let _ = delay; self.discard(true); }
            }
            Ok(Ok(ResumeStep::ChildI32 { module, name, argument, snapshot })) => {
                if self.cancel.is_cancelled() {
                    self.discard(false);
                    return;
                }
                if self.serial_start() {
                    self.start_serial(crate::ir::ResumePc::FIRST, module, name, argument, snapshot);
                    return;
                }
                // One pool, scope, frame budget and admission-failure path
                // for both the producer and its non-blocking consumer.
                let Ok(admission) = self.reserve_child() else {
                    let failed = !self.cancel.is_cancelled();
                    self.discard(failed);
                    return;
                };
                let child = self.ticket.0.admit_resume(
                    self.program.clone(), module, name,
                    [Some(SendValue::Int(i64::from(argument))), None, None, None],
                    std::array::from_fn(|_| None), Some(self.id), None, None,
                    admission,
                );
                crate::builtins::register_child_resume(self.id, child, self, snapshot);
            }
            Ok(Ok(ResumeStep::NextChild { to, module, name, argument, snapshot })) => {
                self.start_serial(to, module, name, argument, snapshot);
            }
            Ok(Ok(ResumeStep::CompleteI32(value))) => self.finish(Ok(Some(value))),
            Ok(Ok(ResumeStep::Await(Some(next)))) => {
                let budget = self.repeat_budget - i64::from(next == self.pc);
                if budget < 0 {
                    self.discard(true);
                    return;
                }
                let key = format!("m{}::{}", self.module, self.name);
                let target = self
                    .program
                    .continuation(&key)
                    .filter(|plan| {
                        plan.site(self.pc)
                            .is_some_and(|site| site.edge.permits(next))
                    })
                    .and_then(|plan| plan.select_task_slot(next, budget))
                    .and_then(|slot| self.targets.get(slot))
                    .and_then(Clone::clone);
                let Some(target) = target else {
                    self.discard(true);
                    return;
                };
                self.repeat_budget = budget;
                self.pc = next;
                crate::builtins::register_resume(target, self.id, self);
            }
            Ok(Ok(ResumeStep::Await(None))) => self.discard(false),
            Ok(Err(diagnostics)) => {
                let failed = !self.cancel.is_cancelled();
                if failed {
                    for diagnostic in diagnostics {
                        if diagnostic.code.as_deref() == Some("E_TASK_PANIC") {
                            continue;
                        }
                        eprintln!(
                            "[wang] coroutine `{}` failed: {}",
                            self.name, diagnostic.message
                        );
                    }
                }
                self.discard(failed);
            }
            Err(_) => {
                eprintln!("[wang] a coroutine panicked");
                self.discard(true);
            }
        }
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
type TimerQueue = crate::timer_queue::TimerQueue<TimerTicket>;

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
struct TimerTicket {
    id: i64,
    cancel: Arc<crate::builtins::TaskCancellation>,
    pending: FinishGuard,
    admission: Option<Admission>,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl crate::timer_queue::DeadlineTicket for TimerTicket {
    // Tuple fields drop in order after service accounting: first the
    // scheduler's pending guard, then the optional invocation reservation.
    type Retirement = (FinishGuard, Option<Admission>);

    fn cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    fn finish(self) -> Self::Retirement {
        crate::builtins::task_finish(self.id);
        (self.pending, self.admission)
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
fn timer_services() -> &'static Mutex<Vec<std::sync::Weak<TimerQueue>>> {
    static SERVICES: std::sync::OnceLock<Mutex<Vec<std::sync::Weak<TimerQueue>>>> =
        std::sync::OnceLock::new();
    SERVICES.get_or_init(|| Mutex::new(Vec::new()))
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) fn notify_timer_cancellation() {
    let live = {
        let mut services = timer_services().lock().expect("timer service index poisoned");
        let mut live = Vec::new();
        services.retain(|service| {
            if let Some(service) = service.upgrade() {
                live.push(service);
                true
            } else {
                false
            }
        });
        live
    };
    for service in live {
        service.cancellation_changed();
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
type LocalIoService = crate::local_io::LocalReadService<LocalIoTicket>;

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
struct LocalIoTicket {
    id: i64,
    cancel: Arc<crate::builtins::TaskCancellation>,
    evidence: mpsc::Sender<(crate::local_io::ReadCompletion, Option<u8>)>,
    _pending: FinishGuard,
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl crate::local_io::ReadTicket for LocalIoTicket {
    fn cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    fn finish(self, result: crate::local_io::ReadCompletion) {
        let published = crate::builtins::task_finish_local_io(self.id, result);
        let _ = self.evidence.send((result, published));
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
fn private_io_services() -> &'static Mutex<Vec<std::sync::Weak<LocalIoService>>> {
    static SERVICES: std::sync::OnceLock<Mutex<Vec<std::sync::Weak<LocalIoService>>>> =
        std::sync::OnceLock::new();
    SERVICES.get_or_init(|| Mutex::new(Vec::new()))
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) fn notify_private_local_io_cancellation() {
    let live = {
        let mut services = private_io_services().lock().expect("local I/O index poisoned");
        let mut live = Vec::new();
        services.retain(|service| {
            if let Some(service) = service.upgrade() {
                live.push(service);
                true
            } else {
                false
            }
        });
        live
    };
    for service in live {
        service.cancellation_changed();
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Scheduler {
    pub(crate) fn new(parallelism: usize, fs_grants: Arc<crate::builtins::FsGrants>) -> Arc<Self> {
        let parallelism = parallelism.max(1);
        let (tx, rx) = mpsc::channel::<Work>();
        let state = Arc::new(State {
            pending: AtomicUsize::new(0),
            lock: Mutex::new(()),
            done: Condvar::new(),
        });
        let rx = Arc::new(Mutex::new(rx));
        let mut workers = 0;
        for _ in 0..parallelism {
            if spawn_worker(rx.clone(), state.clone(), workers) {
                workers += 1;
            }
        }
        static NEXT_SCHEDULER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Arc::new(Self {
            fs_grants,
            tx,
            rx,
            state,
            parallelism,
            workers: AtomicUsize::new(workers),
            resumable: AtomicUsize::new(0),
            identity: NEXT_SCHEDULER.fetch_add(1, Ordering::Relaxed),
            #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
            timers: std::sync::OnceLock::new(),
            #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
            local_io: std::sync::OnceLock::new(),
        })
    }

    pub(crate) fn identity(&self) -> u64 {
        self.identity
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    fn schedule_deadline(
        self: &Arc<Self>,
        parent: Option<i64>,
        at: std::time::Instant,
        mut admission: Option<Admission>,
    ) -> i64 {
        let service = self.timers.get_or_init(|| {
            let service = TimerQueue::new();
            let mut services = timer_services().lock().expect("timer service index poisoned");
            services.retain(|service| service.strong_count() != 0);
            services.push(Arc::downgrade(&service));
            service
        });
        let (task, cancel) = crate::builtins::create_task_state(None, parent, self.identity());
        if let Some(ticket) = &mut admission {
            ticket.bind(&cancel);
        }
        self.state.pending.fetch_add(1, Ordering::SeqCst);
        let ticket = TimerTicket {
            id: task,
            cancel,
            pending: FinishGuard(self.clone(), false),
            admission,
        };
        if let Err((ticket, reason)) = service.register(at, ticket) {
            crate::builtins::task_mark_deadline_failed(task, reason);
            // Capacity / reactor creation failed before active increment.
            // Publish Failed once, then retire locally without a callback.
            drop(crate::timer_queue::DeadlineTicket::finish(ticket));
        }
        task
    }

    pub(crate) fn admit_resume(
        self: &Arc<Self>,
        program: Arc<CheckedProject>,
        module: usize,
        name: String,
        captures: [Option<SendValue>; crate::ir::RESUME_SLOTS],
        targets: [Option<Arc<crate::builtins::TaskSlot>>; crate::ir::RESUME_SLOTS],
        parent: Option<i64>,
        awaited: Option<Arc<crate::builtins::TaskSlot>>,
        permit: Option<crate::interp::ResumePermit>,
        admission: Option<Admission>,
    ) -> i64 {
        let (id, cancel) = crate::builtins::create_task_state(None, parent, self.identity());
        match self.prepare_member(program, module, name, captures, targets, id, cancel, admission) {
            Ok(mut frame) => {
                if let Some(mut permit) = permit {
                    permit.bind_frame(id);
                    frame.permit = Some(permit);
                }
                if let Some(target) = awaited {
                    crate::builtins::register_resume(target, id, frame);
                } else {
                    frame.begin();
                }
            }
            Err(guard) => {
                crate::builtins::task_mark_failed(id);
                crate::builtins::task_finish(id);
                drop(permit);
                drop(guard);
            }
        }
        id
    }

    // After the real scoped link exists, either the frame or the caller
    // publishing its capacity failure must hold this one reservation.
    fn prepare_member(
        self: &Arc<Self>,
        program: Arc<CheckedProject>,
        module: usize,
        name: String,
        captures: [Option<SendValue>; crate::ir::RESUME_SLOTS],
        targets: [Option<Arc<crate::builtins::TaskSlot>>; crate::ir::RESUME_SLOTS],
        id: i64,
        cancel: Arc<crate::builtins::TaskCancellation>,
        mut admission: Option<Admission>,
    ) -> Result<Box<ResumeJob>, Option<Admission>> {
        let Some(mut frame) = self.prepare_resume(program, module, name, captures, targets, id, cancel.clone()) else {
            if let Some(ticket) = &mut admission {
                ticket.bind(&cancel);
            }
            return Err(admission);
        };
        if let Some(ticket) = admission {
            frame.attach_invocation(ticket);
        }
        Ok(frame)
    }

    pub(crate) fn prepare_resume(
        self: &Arc<Self>,
        program: Arc<CheckedProject>,
        module: usize,
        name: String,
        captures: [Option<SendValue>; crate::ir::RESUME_SLOTS],
        targets: [Option<Arc<crate::builtins::TaskSlot>>; crate::ir::RESUME_SLOTS],
        id: i64,
        cancel: Arc<crate::builtins::TaskCancellation>,
    ) -> Option<Box<ResumeJob>> {
        self.resumable
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |count| {
                (count < crate::ir::MAX_RESUMABLE_TASKS).then_some(count + 1)
            })
            .ok()?;
        let repeat_budget = program
            .continuation(&format!("m{module}::{name}"))
            .and_then(|plan| plan.counted_loop.as_ref())
            .map_or(0, |loop_| loop_.trips - 1);
        self.state.pending.fetch_add(1, Ordering::SeqCst);
        Some(Box::new(ResumeJob {
            captures,
            permit: None,
            serial: None,
            program,
            module,
            name,
            pc: crate::ir::ResumePc::FIRST,
            repeat_budget,
            targets,
            spills: std::array::from_fn(|_| None),
            id,
            cancel,
            ticket: FinishGuard(self.clone(), true),
            admission: None,
            #[cfg(test)]
            after_step: None,
            #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
            after_owned_deadline: None,
        }))
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn produce_deadline(
        self: &Arc<Self>,
        parent: Option<i64>,
        delay: i64,
        admission: Option<Admission>,
    ) -> i64 {
        use crate::ir::DeadlineFailure;
        match crate::ir::task_delay_ms(delay) {
            None => self.reject_deadline(parent, DeadlineFailure::OutOfRange, admission),
            Some(ms) => match std::time::Instant::now().checked_add(std::time::Duration::from_millis(ms)) {
                Some(at) => self.schedule_deadline(parent, at, admission),
                None => self.reject_deadline(parent, DeadlineFailure::ServiceUnavailable, admission),
            },
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    fn reject_deadline(
        &self,
        parent: Option<i64>,
        reason: crate::ir::DeadlineFailure,
        mut admission: Option<Admission>,
    ) -> i64 {
        // A failed Task still belongs to its scope and registry, but no
        // pending deadline/worker ticket is allocated for invalid input.
        let (task, cancel) = crate::builtins::create_task_state(None, parent, self.identity());
        if let Some(ticket) = &mut admission {
            ticket.bind(&cancel);
        }
        crate::builtins::task_mark_deadline_failed(task, reason);
        crate::builtins::task_finish(task);
        drop(admission);
        task
    }

    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    fn private_local_io_service(&self) -> Arc<LocalIoService> {
        self.local_io.get_or_init(|| {
            let service = LocalIoService::new();
            let mut services = private_io_services().lock().expect("local I/O index poisoned");
            services.retain(|service| service.strong_count() != 0);
            services.push(Arc::downgrade(&service));
            service
        }).clone()
    }

    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    fn private_local_read(
        self: &Arc<Self>,
        parent: Option<i64>,
        evidence: mpsc::Sender<(crate::local_io::ReadCompletion, Option<u8>)>,
    ) -> Result<(i64, usize), u32> {
        self.private_local_read_until(parent, evidence, std::time::Duration::from_secs(30))
    }

    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    fn private_local_read_until(
        self: &Arc<Self>,
        parent: Option<i64>,
        evidence: mpsc::Sender<(crate::local_io::ReadCompletion, Option<u8>)>,
        budget: std::time::Duration,
    ) -> Result<(i64, usize), u32> {
        let service = self.private_local_io_service();
        let (request, id) = service.start(budget, || {
            let (id, cancel) = crate::builtins::create_task_state(None, parent, self.identity());
            self.state.pending.fetch_add(1, Ordering::SeqCst);
            let ticket = LocalIoTicket {
                id, cancel, evidence, _pending: FinishGuard(self.clone(), false),
            };
            (ticket, id)
        })?;
        Ok((id, request))
    }

    // The private target parks an ordinary worker until main observes
    // the announcement. Never enqueue it without a second live worker.
    pub(crate) fn can_dispatch_drain(&self) -> bool {
        self.workers.load(Ordering::SeqCst) >= 2
    }

    // The seeded branch has three independent blocking gate workers.
    // Its ordinary parent must still be able to receive and acknowledge.
    pub(crate) fn can_dispatch_select(&self) -> bool {
        self.workers.load(Ordering::SeqCst) >= 4
    }

    pub(crate) fn parallelism(&self) -> usize {
        self.parallelism
    }

    /// Grow the worker pool when a coroutine blocks in `task.join`. A fixed
    /// pool can deadlock when every worker is a parent waiting for a child
    /// that is still queued; Go grows its M set for the same reason.
    pub(crate) fn grow(&self) {
        let index = self.workers.fetch_add(1, Ordering::SeqCst);
        if index >= 1024 {
            self.workers.fetch_sub(1, Ordering::SeqCst);
            return;
        }
        if !spawn_worker(self.rx.clone(), self.state.clone(), index) {
            self.workers.fetch_sub(1, Ordering::SeqCst);
        }
    }

    pub(crate) fn submit(
        self: &Arc<Self>,
        program: Arc<CheckedProject>,
        module: usize,
        name: String,
        args: Vec<SendValue>,
    ) {
        // Explicitly detached work does not inherit an invocation.
        self.submit_job(program, module, name, args, None, None, false, None, None);
    }

    pub(crate) fn submit_task(
        self: &Arc<Self>,
        program: Arc<CheckedProject>,
        module: usize,
        name: String,
        args: Vec<SendValue>,
        task_id: i64,
        cancel: Arc<crate::builtins::TaskCancellation>,
        fallible: bool,
        scope: Option<crate::interp::JobPermit>,
        mut admission: Option<Admission>,
    ) -> bool {
        if let Some(ticket) = &mut admission { ticket.bind(&cancel); }
        self.submit_job(
            program,
            module,
            name,
            args,
            Some(cancel),
            Some(task_id),
            fallible,
            scope,
            admission,
        )
    }

    fn submit_job(
        self: &Arc<Self>,
        program: Arc<CheckedProject>,
        module: usize,
        name: String,
        args: Vec<SendValue>,
        cancel: Option<Arc<crate::builtins::TaskCancellation>>,
        task_id: Option<i64>,
        fallible: bool,
        scope: Option<crate::interp::JobPermit>,
        admission: Option<Admission>,
    ) -> bool {
        self.state.pending.fetch_add(1, Ordering::SeqCst);
        let job = Job {
            scheduler: self.clone(),
            program,
            module,
            name,
            args,
            cancel,
            task_id,
            fallible,
            scope,
            ticket: FinishGuard(self.clone(), false),
            admission,
        };
        self.enqueue(Work::Ordinary(job))
    }

    fn enqueue(&self, job: Work) -> bool {
        let rejected = if self.workers.load(Ordering::SeqCst) == 0 {
            Some(job)
        } else {
            self.tx.send(job).err().map(|failure| failure.0)
        };
        let Some(rejected) = rejected else {
            return true;
        };
        match rejected {
            Work::Resumed(frame, _) => frame.discard(true),
            #[cfg(test)]
            Work::Probe(_) => panic!("probe needs a live scheduler"),
            Work::Ordinary(Job {
                args,
                task_id,
                mut ticket,
                scope,
                admission,
                ..
            }) => {
                drop(scope);
                drop(args);
                ticket.release_slot();
                if let Some(id) = task_id {
                    crate::builtins::task_mark_failed(id);
                    crate::builtins::task_finish(id);
                } else {
                    eprintln!("[wang] could not admit a coroutine");
                }
                drop(ticket);
                drop(admission);
            }
        }
        false
    }

    /// A snapshot for refusing reuse, never a reason to wait for another
    /// invocation. Every registered timer holds pending until its terminal
    /// callback and active decrement are both complete, including unowned
    /// timers. An idle reactor exiting its loop needs no invocation state.
    pub(crate) fn reusable_after_failure(&self) -> bool {
        if self.state.pending.load(Ordering::SeqCst) != 0 {
            return false;
        }
        #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if self.local_io.get().is_some() {
            return false;
        }
        true
    }

    fn finish(&self) {
        // Hold the same lock as `wait` while dropping `pending`: otherwise a
        // waiter can observe `pending > 0`, be preempted before `wait`, and
        // miss the final `notify_all`.
        let _guard = self.state.lock.lock().expect("scheduler lock poisoned");
        if self.state.pending.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.state.done.notify_all();
        }
    }

    pub(crate) fn wait(&self) {
        let mut guard = self.state.lock.lock().expect("scheduler lock poisoned");
        while self.state.pending.load(Ordering::SeqCst) > 0 {
            guard = self
                .state
                .done
                .wait(guard)
                .expect("scheduler wait poisoned");
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            drop(guard);
            if let Some(service) = self.timers.get() {
                service.wait_idle();
            }
            #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
            if let Some(service) = self.local_io.get() {
                service.wait_idle();
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct FinishGuard(Arc<Scheduler>, bool);
#[cfg(not(target_arch = "wasm32"))]
impl FinishGuard {
    fn release_slot(&mut self) {
        if std::mem::take(&mut self.1) {
            self.0.resumable.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for FinishGuard {
    fn drop(&mut self) {
        self.release_slot();
        self.0.finish();
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct TaskFinishGuard(Option<i64>);

#[cfg(not(target_arch = "wasm32"))]
impl Drop for TaskFinishGuard {
    fn drop(&mut self) {
        if let Some(id) = self.0 {
            crate::builtins::task_finish(id);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_worker(rx: Arc<Mutex<mpsc::Receiver<Work>>>, state: Arc<State>, index: usize) -> bool {
    std::thread::Builder::new()
        .name(format!("wang-worker-{index}"))
        .spawn(move || {
            crate::builtins::set_worker_thread_id(index as i64 + 2);
            worker_loop(rx, state, index)
        })
        .is_ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn worker_loop(rx: Arc<Mutex<mpsc::Receiver<Work>>>, _state: Arc<State>, index: usize) {
    loop {
        let job = {
            let receiver = rx.lock().expect("scheduler receiver poisoned");
            match receiver.recv() {
                Ok(job) => job,
                Err(_) => return,
            }
        };
        let job = match job {
            Work::Ordinary(job) => job,
            Work::Resumed(frame, value) => {
                frame.execute(value, index);
                continue;
            }
            #[cfg(test)]
            Work::Probe(callback) => {
                callback();
                continue;
            }
        };
        // Reverse drop order: publish task terminal state, release the
        // scheduler pending ticket, then signal invocation quiescence.
        let admission = job.admission;
        let owner = admission.as_ref().map(Admission::owner);
        let _guard = job.ticket;
        let task_id = job.task_id;
        let _task_guard = TaskFinishGuard(task_id);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let mut vm = Vm::<StdHost>::new(StdHost::new());
            vm.attach_scheduler(job.scheduler.clone());
            vm.mark_worker();
            if let Some(owner) = owner {
                if job.cancel.as_ref().is_some_and(|flag| flag.is_cancelled()) {
                    return;
                }
                vm.inherit_root(owner);
            }
            vm.set_profiler_tag(format!("worker-{index}"));
            let cancel = job.cancel.clone();
            if let Some(flag) = &cancel {
                vm.enter_task(job.task_id, flag.clone());
            }
            let cancelled = || cancel.as_ref().is_some_and(|flag| flag.is_cancelled());
            if let Err(diagnostics) = vm.load(job.program, false) {
                if !cancelled() {
                    for diagnostic in diagnostics {
                        eprintln!("[wang] coroutine load error: {}", diagnostic.message);
                    }
                }
                return;
            }
            vm.set_fallible_task(job.fallible);
            // Only a successfully installed ordinary job may enter a parent.
            // Until its Send commits the permit owns failure notification.
            let failure_gate = job.scope.as_ref().and_then(|entry| entry.private_failure_gate());
            let mut gated = vm.install_job_permit(job.scope);
            if gated.as_ref().is_some_and(|guard| {
                !guard.matches(job.task_id, job.module, &job.name, &job.args)
            }) {
                return; // guard closes the missing startup notification
            }

            let args = job.args.into_iter().map(SendValue::into_value).collect();
            let outcome = vm.run_function(job.module, &job.name, args);
            if outcome.is_ok() {
                if let Some(guard) = &mut gated { guard.complete(); }
            }
            if let Err(diagnostics) = outcome {
                if let Some((task, gate)) = job.task_id.zip(failure_gate) {
                    crate::builtins::private_gate_error(task, gate);
                }
                if !cancelled() {
                    for diagnostic in diagnostics {
                        if diagnostic.code.as_deref() == Some("E_TASK_PANIC") {
                            continue;
                        }
                        eprintln!(
                            "[wang] coroutine `{}` failed: {}",
                            job.name, diagnostic.message
                        );
                    }
                }
            }
        }));
        if result.is_err() {
            eprintln!("[wang] a coroutine panicked");
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod resume_tests {
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    mod typed_graph;
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    mod typed_select;
    use super::*;
    use crate::{
        builtins::{
            cancel_resume_probe, create_task_state, probe_resume, probe_scope, register_resume,
            resume_target, task_finish, task_object,
        },
        driver::build_sources,
        value::Shared,
        Span,
    };
    use std::time::{Duration, Instant};

    const TIMEOUT: Duration = Duration::from_secs(10);

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    mod scope_return;

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    // Hold the only worker, then release it up to the next explicit
    // barrier. The harness observes queued jobs but never executes them.
    fn hold_worker(scheduler: &Scheduler, previous: Option<mpsc::Sender<()>>) -> mpsc::Sender<()> {
        let (enter, entered) = mpsc::channel();
        let (release, proceed) = mpsc::channel();
        scheduler.enqueue(Work::Probe(Box::new(move || {
            enter.send(()).unwrap();
            proceed.recv_timeout(TIMEOUT).unwrap();
        })));
        if let Some(previous) = previous {
            previous.send(()).unwrap();
        }
        entered.recv_timeout(TIMEOUT).unwrap();
        release
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
    fn p01_scoped_ancestor_joins_only_its_own_parent_after_ready() {
        use crate::builtins::{probe_task_registry, ResumeJoin, TaskOutcome};
        struct Probe {
            pool: Arc<Scheduler>,
            stale: bool,
            ids: Option<mpsc::Receiver<(i64, i64)>>,
            output: String,
        }
        impl crate::Host for Probe {
            fn print(&mut self, text: &str) {
                self.output.push_str(text);
                if text != "dispatch\n" { return; }
                let pool = self.pool.clone();
                let stale = self.stale;
                let (send, rx) = mpsc::channel();
                self.ids = Some(rx);
                // Single worker: install a second barrier behind the actual
                // callback, but before its child can execute.
                self.pool.enqueue(Work::Probe(Box::new(move || {
                    let callback = pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
                    let Work::Ordinary(job) = &callback else { panic!("missing ancestor job") };
                    let parent = job.task_id.unwrap();
                    assert!(pool.enqueue(callback));
                    let scheduler = pool.clone();
                    pool.enqueue(Work::Probe(Box::new(move || {
                        let mut work = scheduler.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
                        let Work::Resumed(frame, ResumeDelivery::Ready(ResumeJoin::Terminal(TaskOutcome::Completed))) =
                            &mut work else { panic!("expected one real Ready") };
                        assert_eq!(frame.pc, crate::ir::ResumePc::FIRST);
                        assert_eq!(probe_scope(parent), (1, true, false));
                        assert_eq!(probe_resume(parent).0, 0);
                        assert!(crate::builtins::has_active_parent(frame.id, parent, Some(&frame.cancel)));
                        assert!(matches!(&frame.captures[1], Some(SendValue::Handle {id,..}) if *id == parent));
                        if stale { frame.captures[1] = frame.captures[0].clone(); }
                        send.send((parent, frame.id)).unwrap();
                        assert!(scheduler.enqueue(work));
                    })));
                })));
            }
            fn eprint(&mut self, text: &str) { panic!("{text}"); }
            fn now_ms(&mut self) -> i64 { 0 }
        }
        let source = include_str!("../tests/support/typed_unit_scope_ancestor.wang.txt")
            .replacen("let scope =", "Io.Println(\"dispatch\"); let scope =", 1);
        let p = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
        for stale in [false, true] {
            let pool = Scheduler::new(1, Arc::default());
            let mut vm = Vm::new(Probe { pool: pool.clone(), stale, ids: None, output: String::new() });
            vm.attach_scheduler(pool.clone());
            vm.load(p.clone(), false).unwrap();
            for name in ["exercise_ancestor", "ancestor_parent", "constrained"] {
                assert!(vm.run_function(p.entry, name, vec![]).is_err());
            }
            assert_eq!(probe_task_registry(pool.identity()), (0, 0, 0, 0));
            let result = vm.run();
            let (parent, child) = vm.host().ids.take().unwrap().recv_timeout(TIMEOUT).unwrap();
            if stale {
                assert!(result.unwrap_err().iter().any(|d| d.message.contains("assertion failed")));
                assert_eq!(vm.host().output, "dispatch\n");
            } else {
                assert_eq!(result.unwrap(), 0);
                assert_eq!(vm.host().output, "dispatch\nancestor join delivered false\n");
            }
            assert_eq!(probe_resume(parent), (0, false, stale));
            assert_eq!(probe_resume(child), (0, false, stale));
            assert_eq!(probe_task_registry(pool.identity()), (0, 3, 0, 0));
            assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
            assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
            assert_eq!(pool.workers.load(Ordering::SeqCst), 1);
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
    fn p01_scoped_selected_unit_ancestor_discards_without_waiter_or_delivery() {
        use crate::builtins::{call_builtin, probe_task_registry};
        let source = include_str!("../tests/support/typed_unit_scope_ancestor.wang.txt");
        let p = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        for cancelled in [false, true] {
            let pool = Scheduler::new(1, Arc::default());
            let held = hold_worker(&pool, None);
            let new_task = |parent| create_task_state(None, parent, pool.identity());
            let (ancestor, _) = new_task(None);
            let (parent, _) = new_task(Some(ancestor));
            let (child, flag) = new_task(Some(parent));
            let target = |id| resume_target(&task_object(id), pool.identity(), 0, Span::default()).unwrap();
            let selected = target(ancestor);
            let mut vm = Vm::new(crate::BufferHost::new());
            let channel = call_builtin(&mut vm, "Channel.Create", vec![crate::Value::Int(1)], 0, Span::default()).unwrap();
            let captures = [
                Some(SendValue::from_value(&task_object(ancestor)).unwrap()),
                Some(SendValue::from_value(&task_object(parent)).unwrap()),
                Some(SendValue::from_value(&channel).unwrap()),
                None,
            ];
            // Drive the private admission boundary with a real grandparent
            // in slot 0, not a source-level second await or an injected Cycle.
            let frame = pool.prepare_resume(p.clone(), p.entry, "constrained".into(), captures,
                [Some(selected.clone()), Some(target(parent)), None, None], child, flag).unwrap();
            task_finish(parent);
            assert_eq!(probe_scope(parent), (1, true, false));
            if cancelled { assert!(cancel_resume_probe(child)); }
            register_resume(selected, child, frame);
            assert!(pool.rx.lock().unwrap().try_recv().is_err());
            assert_eq!(probe_resume(ancestor), (0, false, false));
            assert_eq!(probe_scope(ancestor), (0, false, false));
            assert_eq!(probe_resume(child), (0, cancelled, !cancelled));
            assert_eq!(probe_resume(parent), (0, cancelled, !cancelled));
            assert_eq!(probe_scope(parent), (0, true, true));
            assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
            assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
            task_finish(ancestor);
            assert_eq!(probe_resume(ancestor), (0, cancelled, !cancelled));
            assert_eq!(probe_task_registry(pool.identity()), (0, 3, 0, 0));
            held.send(()).unwrap();
        }
    }


    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
    fn p01_scoped_failure_tree_keeps_the_first_observer_and_drains_the_sibling() {
        use crate::builtins::{close_drain_input, probe_task_registry};
        use crate::ir::MAX_RESUMABLE_TASKS;

        struct Probe {
            pool: Arc<Scheduler>,
            mode: &'static str,
            ids: Option<mpsc::Receiver<[i64; 4]>>,
            observed: Option<[i64; 4]>,
            output: String,
        }
        impl crate::Host for Probe {
            fn print(&mut self, text: &str) {
                self.output.push_str(text);
                let pool = &self.pool;
                if text == "dispatch\n" {
                    if self.mode == "capacity" {
                        assert_eq!(pool.resumable.swap(MAX_RESUMABLE_TASKS, Ordering::SeqCst), 0);
                    }
                    // The target owns one worker. Attach a test-only probe
                    // to the real callback on the other, before dispatch.
                    let (tx, rx) = mpsc::channel();
                    self.ids = Some(rx);
                    let scheduler = pool.clone();
                    let interrupt = self.mode == "second";
                    pool.enqueue(Work::Probe(Box::new(move || {
                        let mut work = scheduler.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
                        let Work::Ordinary(job) = &mut work else { panic!("missing callback") };
                        let scope = job.task_id.unwrap();
                        let SendValue::Handle { id: target, .. } = job.args[1] else { panic!("missing target") };
                        let SendValue::Handle { id: children, .. } = job.args[3] else { panic!("missing channel") };
                        let Some(crate::interp::JobPermit::Failure(entry)) = job.scope.as_mut() else { panic!("missing grant") };
                        entry.before_second(move |branch, sibling| {
                            tx.send([scope, target, branch, sibling]).unwrap();
                            if interrupt { close_drain_input(children); }
                        });
                        assert!(scheduler.enqueue(work));
                    })));
                }
                if text == "before\n" {
                    let ids = self.ids.take().unwrap().recv_timeout(TIMEOUT).unwrap();
                    assert_ne!(ids[2], ids[3]);
                    self.observed = Some(ids);
                    if self.mode == "second" {
                        // Keep both receives behind a barrier. The real second
                        // Send failed, but the first Task is still buffered.
                        let held = hold_worker(pool, None);
                        assert_eq!(probe_scope(ids[0]), (1, true, false));
                        assert_eq!(probe_resume(ids[1]), (1, false, false));
                        assert_eq!(probe_resume(ids[3]), (0, true, false));
                        held.send(()).unwrap();
                    }
                }
                if text == "draining\n" {
                    // The sibling is still gated. Barrier after the worker
                    // that published the failed branch returned its ticket.
                    let held = hold_worker(pool, None);
                    let [scope, target, branch, sibling] = self.observed.unwrap();
                    assert_eq!(probe_resume(branch), (0, false, true));
                    assert_eq!(probe_scope(scope), (1, true, false));
                    assert_eq!(probe_resume(target), (0, false, false));
                    assert_eq!(probe_resume(sibling), (0, false, false));
                    assert_eq!(probe_task_registry(pool.identity()), (2, 4, 1, 0));
                    held.send(()).unwrap();
                }
            }
            fn eprint(&mut self, text: &str) { panic!("{text}"); }
            fn now_ms(&mut self) -> i64 { 0 }
        }

        let source = include_str!("../tests/support/typed_unit_scope_failure.wang.txt")
            .replacen("let scope =", "Io.Println(\"dispatch\"); let scope =", 1)
            .replacen("let branch =", "Io.Println(\"before\"); let branch =", 1)
            .replacen("let sibling =", "Io.Println(\"branch\"); let sibling =", 1)
            .replacen("Assert(!scope.IsDone());", "Io.Println(\"pair\"); Assert(!scope.IsDone());", 1)
            .replacen("siblings.Send(1);", "Io.Println(\"draining\"); siblings.Send(1);", 1);
        let project = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
        for mode in ["normal", "second", "capacity"] {
            let pool = Scheduler::new(2, Arc::default());
            let mut vm = Vm::new(Probe { pool: pool.clone(), mode, ids: None, observed: None, output: String::new() });
            vm.attach_scheduler(pool.clone());
            vm.load(project.clone(), false).unwrap();
            for name in ["exercise_failure", "failure_tree", "unaffected", "resumed_parent", "nested_panic"] {
                assert!(vm.run_function(project.entry, name, vec![]).is_err());
            }
            assert_eq!(probe_task_registry(pool.identity()), (0, 0, 0, 0));
            let result = vm.run();
            let [scope, target, branch, sibling] = vm.host().observed.expect("first committed observer");
            assert_eq!(probe_resume(scope), (0, false, true));
            assert!(!probe_resume(branch).1, "a committed branch was revoked");
            assert!(!probe_resume(target).1, "the external task was cancelled");
            match mode {
                "normal" => {
                    assert_eq!(result.unwrap(), 0);
                    assert_eq!(vm.host().output, "dispatch\nbefore\nbranch\npair\ndraining\nfailure propagated without cancelling sibling\n");
                    assert_eq!(probe_resume(sibling), (0, false, false));
                }
                "second" => {
                    assert!(result.unwrap_err().iter().any(|d| d.message.contains("channel is closed for receive")));
                    assert_eq!(vm.host().output, "dispatch\nbefore\nbranch\n");
                    assert_eq!(probe_resume(sibling), (0, true, false));
                    assert_eq!(probe_resume(target), (0, false, true));
                    assert_eq!(probe_resume(branch), (0, false, false));
                }
                _ => {
                    // Admission produced a real Failed branch and the pair
                    // was read before the original source assertion failed.
                    assert!(result.unwrap_err().iter().any(|d| d.message.contains("assertion failed")));
                    assert_eq!(vm.host().output, "dispatch\nbefore\nbranch\npair\n");
                    assert_eq!(probe_resume(branch), (0, false, true));
                    assert_eq!(probe_resume(sibling), (0, false, true));
                    assert_eq!(probe_resume(target), (0, false, true));
                }
            }
            let occupied = if mode == "capacity" { MAX_RESUMABLE_TASKS } else { 0 };
            assert_eq!(pool.resumable.swap(0, Ordering::SeqCst), occupied);
            let tasks = if mode == "capacity" { 5 } else { 6 };
            assert_eq!(probe_task_registry(pool.identity()), (0, tasks, 0, 0));
            assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
            assert_eq!(pool.workers.load(Ordering::SeqCst), 2);
        }
    }


    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
    fn p01_scoped_drain_registers_one_leaf_before_publication_or_unblocks_both_waits() {
        use crate::builtins::probe_task_registry;
        use crate::ir::MAX_RESUMABLE_TASKS;

        struct Observer {
            pool: Arc<Scheduler>,
            occupied: usize,
            published: bool,
            identities: Option<mpsc::Receiver<(i64, i64)>>,
        }
        impl crate::Host for Observer {
            fn print(&mut self, text: &str) {
                let pool = &self.pool;
                if text == "dispatch\n" {
                    assert_eq!(pool.resumable.swap(self.occupied, Ordering::SeqCst), 0);
                    let (send, rx) = mpsc::channel();
                    self.identities = Some(rx);
                    // The target is gated. Observe the real callback at the
                    // only remaining worker, then resume ordinary dispatch.
                    let scheduler = pool.clone();
                    pool.enqueue(Work::Probe(Box::new(move || {
                        let work = scheduler.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
                        let Work::Ordinary(job) = &work else { panic!("missing callback") };
                        let SendValue::Handle { id, .. } = &job.args[1] else { panic!("missing target") };
                        send.send((job.task_id.unwrap(), *id)).unwrap();
                        assert!(scheduler.enqueue(work));
                    })));
                    return;
                }
                assert_eq!(text, "main-return before scope\n");
                assert!(!self.published);
                self.published = true;
                // One worker is gated. Stop the second after the announcing
                // body returned: ordinary tickets and the parent frame are gone.
                let held = hold_worker(pool, None);
                let (scope, target) = self.identities.as_ref().unwrap().recv_timeout(TIMEOUT).unwrap();
                if self.occupied == 0 {
                    assert_eq!(probe_resume(target), (1, false, false));
                    assert_eq!(probe_scope(scope), (1, true, false));
                    assert_eq!(probe_task_registry(pool.identity()), (4, 1, 2, 0));
                    assert_eq!(pool.state.pending.load(Ordering::SeqCst), 2);
                    assert_eq!(pool.resumable.load(Ordering::SeqCst), 1);
                } else {
                    // A real but capacity-failed leaf has already propagated
                    // failure to both bodies. Its registration still publishes.
                    assert_eq!(probe_resume(target), (0, false, false));
                    assert_eq!(probe_resume(scope), (0, false, true));
                    assert_eq!(probe_task_registry(pool.identity()), (1, 4, 0, 0));
                    assert_eq!(pool.state.pending.load(Ordering::SeqCst), 1);
                }
                held.send(()).unwrap();
            }
            fn eprint(&mut self, text: &str) { panic!("{text}"); }
            fn now_ms(&mut self) -> i64 { 0 }
        }

        let source = include_str!("../tests/support/typed_unit_scope_drain.wang.txt")
            .replacen("Task.LaunchScoped(", "Io.Println(\"dispatch\"); Task.LaunchScoped(", 1);
        let project = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
        for occupied in [0, MAX_RESUMABLE_TASKS - 1, MAX_RESUMABLE_TASKS] {
            let pool = Scheduler::new(2, Arc::default());
            let mut vm = Vm::new(Observer { pool: pool.clone(), occupied, published: false, identities: None });
            vm.attach_scheduler(pool.clone());
            vm.load(project.clone(), false).unwrap();
            assert!(vm.run_function(project.entry, "drain_scope", vec![]).unwrap_err()
                .iter().any(|e| e.message.contains("missing checked nested drain entry")));
            let result = vm.run();
            let terminal = if occupied == MAX_RESUMABLE_TASKS {
                assert!(!vm.host().published);
                let (scope, target) = vm.host().identities.as_ref().unwrap().recv_timeout(TIMEOUT).unwrap();
                assert_eq!(probe_resume(scope), (0, false, true));
                assert!(!probe_resume(target).1, "unrelated target was cancelled");
                assert!(result.unwrap_err().iter()
                    .any(|e| e.message.contains("channel is closed for receive")));
                4
            } else {
                assert_eq!(result.unwrap(), 0);
                assert!(vm.host().published);
                5
            };
            assert_eq!(pool.resumable.swap(0, Ordering::SeqCst), occupied);
            assert_eq!(probe_task_registry(pool.identity()), (0, terminal, 0, 0));
            assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
            assert_eq!(pool.workers.load(Ordering::SeqCst), 2);
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
    fn p01_scoped_send_keeps_the_child_link_and_unblocks_a_failed_handoff() {
        use crate::builtins::{probe_task_registry, TaskSlot};
        use crate::ir::MAX_RESUMABLE_TASKS;
        type Pin = std::sync::Weak<TaskSlot>;
        struct Observer {
            pool: Arc<Scheduler>,
            mode: &'static str,
            pins: Option<mpsc::Receiver<(i64, i64, Pin, Pin)>>,
            observed: Option<(i64, Pin, Pin)>,
        }
        impl crate::Host for Observer {
            fn print(&mut self, text: &str) {
                let pool = &self.pool;
                if text == "dispatch\n" {
                    if self.mode == "queue refusal" {
                        assert_eq!(pool.workers.swap(0, Ordering::SeqCst), 1);
                        return;
                    }
                    if self.mode == "child refusal" {
                        // Simulate occupied slots, not synthetic child records.
                        assert_eq!(pool.resumable.swap(MAX_RESUMABLE_TASKS, Ordering::SeqCst), 0);
                        return;
                    }
                    // One worker is available. Inspect the actual ordinary
                    // parent job, then return it to that same worker.
                    let (send, receive) = mpsc::channel();
                    self.pins = Some(receive);
                    let scheduler = pool.clone();
                    let stale = self.mode == "wrong entry";
                    pool.enqueue(Work::Probe(Box::new(move || {
                        let mut work = scheduler.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
                        let Work::Ordinary(parent) = &mut work else { panic!("missing parent"); };
                        assert!(parent.scope.is_some());
                        let scope = parent.task_id.unwrap();
                        let SendValue::Handle { id, .. } = &parent.args[0] else { panic!("missing target"); };
                        let target = *id;
                        let pin = |id| Arc::downgrade(&resume_target(
                            &task_object(id), scheduler.identity(), 0, Span::default(),
                        ).unwrap());
                        send.send((scope, target, pin(scope), pin(target))).unwrap();
                        if stale { parent.name = "empty".into(); }
                        scheduler.enqueue(work);
                    })));
                    return;
                }
                assert_eq!(text, "parked\n");
                let held = hold_worker(pool, None);
                let (scope, target, parent_pin, target_pin) = self.pins.as_ref().unwrap().recv_timeout(TIMEOUT).unwrap();
                assert_eq!(probe_scope(scope), (1, true, false));
                assert_eq!(probe_resume(target), (1, false, false));
                assert_eq!(probe_task_registry(pool.identity()), (3, 0, 1, 0));
                assert_eq!(pool.state.pending.load(Ordering::SeqCst), 2);
                assert_eq!(pool.resumable.load(Ordering::SeqCst), 1);
                assert_eq!(parent_pin.strong_count(), 2); // registry + child's drain link
                assert_eq!(target_pin.strong_count(), 2); // registry + captured target
                self.observed = Some((target, parent_pin, target_pin));
                held.send(()).unwrap();
            }
            fn eprint(&mut self, text: &str) { panic!("{text}"); }
            fn now_ms(&mut self) -> i64 { 0 }
        }

        // Keep the real checked parent, nested Send and continuation. For
        // dispatch faults the external target must terminate independently:
        // Vm::run also joins unrelated tasks on an error; it cannot release a
        // gate which only a later main statement would have opened.
        let (workers, _) = include_str!("../tests/support/typed_unit_scope_race.wang.txt")
            .split_once("fn main(").unwrap();
        let check = |upstream: &str, assertions: &str| {
            let source = [workers, r#"
                fn empty() {}
                fn main() {
                    let children: Channel<Task> = Channel.Create(1);
                    let effects: Channel<int> = Channel.Create(2);
                "#, upstream, r#"
                    Io.Println("dispatch");
                    let scope = Task.LaunchScoped(parent, target, children, effects);
                    let child = children.Receive();
                "#, assertions, "}"].concat();
            build_sources("main.wang", &[("main.wang".into(), source)]).unwrap()
        };
        let gated = r#"
            let ready: Channel<int> = Channel.Create(1);
            let gate: Channel<int> = Channel.Create(1);
            let target = Task.Launch(gate_worker, ready, gate);
            AssertEq(ready.Receive(), 1);
        "#;
        let completed = check(gated, r#"
            Io.Println("parked");
            gate.Send(1);
            Assert(scope.Join());
            Assert(child.IsCompleted());
            Assert(target.Join());
            AssertEq(effects.Len(), 1);
            AssertEq(effects.Receive(), 1);
        "#);
        let cancelled = check(gated, r#"
            Io.Println("parked");
            Assert(scope.Cancel());
            Assert(!scope.Join());
            Assert(child.IsCancelled());
            Assert(!target.IsCancelled());
            Assert(!target.IsDone());
            gate.Send(1);
            Assert(target.Join());
            AssertEq(effects.Len(), 0);
        "#);
        let failed = check("let target = Task.Launch(empty); Assert(target.Join());", r#"
            Assert(!child.Join());
            Assert(child.IsFailed());
            Assert(!scope.Join());
            Assert(scope.IsFailed());
            AssertEq(effects.Len(), 0);
        "#);
        for mode in ["completed", "cancelled", "queue refusal", "wrong entry", "child refusal"] {
            let live = matches!(mode, "completed" | "cancelled");
            let workers = if live { 2 } else { 1 };
            let pool = Scheduler::new(workers, Arc::default());
            let mut vm = Vm::new(Observer { pool: pool.clone(), mode, pins: None, observed: None });
            vm.attach_scheduler(pool.clone());
            let program = match mode { "completed" => &completed, "cancelled" => &cancelled, _ => &failed };
            vm.load(program.clone(), false).unwrap();
            assert!(vm.run_function(0, "parent", vec![]).unwrap_err().iter()
                .any(|e| e.message.contains("missing checked scoped parent entry")));
            let result = vm.run();
            let total = match mode {
                "queue refusal" => {
                    pool.workers.store(1, Ordering::SeqCst);
                    assert!(result.unwrap_err().iter().any(|e| e.message.contains("could not dispatch scoped parent")));
                    2
                }
                "wrong entry" => {
                    assert!(result.unwrap_err().iter().any(|e| e.message.contains("channel is closed for receive")));
                    2
                }
                _ => {
                    assert_eq!(result.unwrap(), 0);
                    if mode == "child refusal" {
                        assert_eq!(pool.resumable.swap(0, Ordering::SeqCst), MAX_RESUMABLE_TASKS);
                    }
                    3
                }
            };
            if live {
                let (target, parent_pin, target_pin) = vm.host().observed.take().unwrap();
                assert_eq!(probe_resume(target), (0, false, false));
                assert_eq!((parent_pin.strong_count(), target_pin.strong_count()), (1, 1));
            }
            assert_eq!(probe_task_registry(pool.identity()), (0, total, 0, 0));
            assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
            assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
            assert_eq!(pool.workers.load(Ordering::SeqCst), workers);
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
    fn p01_unit_eight_ready_epochs_fill_all_spills_and_drain_the_discarded_call() {
        use crate::builtins::{probe_task_registry, ResumeJoin, TaskOutcome, TaskSlot};
        struct Observer {
            scheduler: Arc<Scheduler>,
            replay: bool,
            held: Option<mpsc::Sender<()>>,
            observed: Option<(i64, std::sync::Weak<TaskSlot>)>,
        }
        impl crate::Host for Observer {
            fn print(&mut self, text: &str) {
                let pool = &self.scheduler;
                if text == "joined\n" {
                    self.held = Some(hold_worker(pool, None));
                    return;
                }
                assert_eq!(text, "discarded\n");
                let mut held = self.held.take().unwrap();
                for (index, used) in [0, 3, 5, 7, 9, 10, 11, 12].into_iter().enumerate() {
                    let mut wake = pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
                    let Work::Resumed(frame, ResumeDelivery::Ready(ResumeJoin::Terminal(TaskOutcome::Completed))) =
                        &mut wake else { panic!("missing ready Unit delivery"); };
                    assert_eq!(frame.pc.number(), index + 1);
                    let [Some(target), None, None, None] = &frame.targets else { panic!("wrong targets"); };
                    let pin = Arc::downgrade(target);
                    let (id, original) = self.observed.get_or_insert_with(|| (frame.id, pin.clone()));
                    assert_eq!(frame.id, *id);
                    assert!(original.ptr_eq(&pin));
                    assert_eq!(probe_task_registry(pool.identity()), (1, 1, 0, 0));
                    assert_eq!(pool.state.pending.load(Ordering::SeqCst), 1);
                    assert_eq!(pool.resumable.load(Ordering::SeqCst), 1);
                    assert!(pool.rx.lock().unwrap().try_recv().is_err());
                    assert_eq!(frame.spills.len(), 12);
                    for (slot, value) in frame.spills.iter().enumerate() {
                        if slot >= used {
                            assert!(value.is_none());
                        } else {
                            let n = match slot { 1 => 3, 2 => 5, 4 => 7, 6 => 11, 8 => 13, _ => 0 };
                            assert!(match value {
                                Some(SendValue::Bool(true)) => n == 0,
                                Some(SendValue::Int(v)) => n != 0 && *v == n,
                                _ => false,
                            }, "invalid spill {slot} at PC{}", index + 1);
                        }
                    }
                    // PC7 cannot import the twelve values committed for PC8.
                    if self.replay && index == 7 {
                        frame.pc = frame.program.continuation("m0::maximum").unwrap().sites[6].pc;
                    }
                    pool.enqueue(wake);
                    if index < 7 { held = hold_worker(pool, Some(held)); }
                }
                // Leave the final ready frame to the ordinary main exit drain.
                held.send(()).unwrap();
            }
            fn eprint(&mut self, text: &str) { panic!("{text}"); }
            fn now_ms(&mut self) -> i64 { 0 }
        }

        // Bracket only the discarded call. Keep the actual worker, the
        // upstream Join and the host's normal blocking exit path unchanged.
        let source = include_str!("../tests/support/typed_unit_sequence_limit.wang.txt")
            .replace("maximum(upstream);", r#"Io.Println("joined"); maximum(upstream); Io.Println("discarded");"#);
        let project = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
        for replay in [false, true] {
            let scheduler = Scheduler::new(1, Arc::default());
            let mut vm = Vm::new(Observer {
                scheduler: scheduler.clone(), replay, held: None, observed: None,
            });
            vm.attach_scheduler(scheduler.clone());
            vm.load(project.clone(), false).unwrap();
            assert_eq!(vm.run().unwrap(), 0);
            let (id, pin) = vm.host().observed.take().unwrap();
            assert_eq!(probe_resume(id), (0, false, replay));
            assert_eq!(probe_task_registry(scheduler.identity()), (0, 2, 0, 0));
            assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 0);
            assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
            assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
            assert_eq!(pin.strong_count(), 1); // registry only
        }

        // A forged ninth site cannot be admitted even with a valid prefix.
        let mut stale = (*project).clone();
        let sites = &mut stale.resumable_tasks.get_mut("m0::maximum").unwrap().sites;
        sites.push(sites[7].clone());
        let scheduler = Scheduler::new(1, Arc::default());
        let mut vm = Vm::new(crate::host::BufferHost::default());
        vm.attach_scheduler(scheduler.clone());
        vm.load(Arc::new(stale), false).unwrap();
        assert!(vm.run().unwrap_err().iter().any(|e| e.message.contains("invalid checked async start")));
        assert_eq!(probe_task_registry(scheduler.identity()), (0, 1, 0, 0));
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
    fn p01_unit_driver_owns_all_three_epochs_including_a_repeated_target() {
        use crate::builtins::{probe_task_registry, ResumeJoin, TaskOutcome};
        use crate::Value;
        assert!(crate::ir::TYPED_ASYNC_ENABLED);
        // Preserve the shared worker and its division helper. The successful
        // control should not print the original failure-only sentinels.
        let source = include_str!("../tests/support/typed_unit_chain.wang.txt");
        let (helpers, _) = source.split_once("fn never(").unwrap();
        let (workers, _) = source.split_once("fn main(").unwrap();
        let probe = [
            &helpers[helpers.find("fn empty(").unwrap()..],
            "fn never() -> int { return 0; } fn consume(x: int, y: int) {}\n",
            &workers[workers.find("async fn spill_failure(").unwrap()..],
            r#"
                fn drive(value: int) {
                    let owner = Arc.New(value);
                    let a = Task.Launch(empty);
                    let b = Task.Launch(empty);
                    let waiting = spill_failure(a, b, owner, EARLY);
                }
                fn main() { drive(VALUE); }
            "#,
        ].concat();
        let check = |value: &str, early: &str| {
            let source = probe.replace("VALUE", value).replace("EARLY", early);
            build_sources("main.wang", &[("main.wang".into(), source)]).unwrap()
        };
        let good = check("74", "false");
        let middle = check("73", "true");
        let last = check("73", "false");
        // Preserve the driver name, arguments and resolved function but
        // forge the edge's identity. A generic "checked" bit cannot admit it.
        let mut stale = (*good).clone();
        let main = stale.functions.get_mut("m0::main").unwrap();
        let crate::ast::Stmt::Expr(call) = &mut main.body.as_mut().unwrap().stmts[0]
            else { panic!("expected a direct driver call"); };
        let source_id = call.id as usize;
        call.id = stale.resolutions.len().try_into().unwrap();
        stale.resolutions.push(stale.resolutions[source_id].clone());
        stale.types.push(stale.types[source_id].clone());
        main.statements = Default::default();
        let scheduler = Scheduler::new(1, Arc::default());
        let mut vm = Vm::new(crate::host::BufferHost::default());
        vm.attach_scheduler(scheduler.clone());
        vm.load(Arc::new(stale), false).unwrap();
        for (name, args) in [("main", vec![]), ("drive", vec![Value::Int(74)])] {
            let errors = vm.run_function(0, name, args).unwrap_err();
            assert!(errors.iter().any(|e| e.message.contains("async driver requires a checked direct call")));
        }
        assert!(matches!(vm.run_function(0, "asNumber", vec![Value::Bool(true)]).unwrap(), Value::Int(1)));
        assert_eq!(probe_task_registry(scheduler.identity()), (0, 0, 0, 0));

        let key = "m0::spill_failure";
        for mode in ["ready", "middle trap", "last trap", "parent parked", "parent ready", "replay"] {
            let scheduler = Scheduler::new(1, Arc::default());
            let mut vm = Vm::new(crate::host::BufferHost::default());
            vm.attach_scheduler(scheduler.clone());
            let program = match mode { "middle trap" => &middle, "last trap" => &last, _ => &good };
            vm.load(program.clone(), false).unwrap();

            let (scope, flag) = create_task_state(None, None, scheduler.identity());
            vm.mark_worker();
            vm.enter_task(Some(scope), flag);
            let held = hold_worker(&scheduler, None);
            vm.run_function(0, "main", vec![]).unwrap();
            task_finish(scope);
            let next = || scheduler.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
            let (a, b) = (next(), next());
            let Work::Ordinary(second) = &b else { panic!("missing second target"); };
            let second = second.task_id.unwrap();
            scheduler.enqueue(a);
            let held = hold_worker(&scheduler, Some(held));
            let wake = next();
            let Work::Resumed(frame, ResumeDelivery::Ready(_)) = &wake else { panic!("missing PC1"); };
            assert_eq!(frame.pc.number(), 1);
            let id = frame.id;
            let Some(SendValue::Arc(owner)) = &frame.captures[2] else { panic!("missing capture"); };
            let owner = Arc::downgrade(owner);
            let pins = [0, 1].map(|i| Arc::downgrade(frame.targets[i].as_ref().unwrap()));
            scheduler.enqueue(wake);
            let held = hold_worker(&scheduler, Some(held));
            assert_eq!(probe_resume(second).0, 1);
            assert_eq!(owner.strong_count(), 2);
            if mode == "parent parked" {
                assert!(cancel_resume_probe(scope));
                assert_eq!(probe_resume(second).0, 0);
                assert_eq!(owner.strong_count(), 0);
            }
            scheduler.enqueue(b);
            let mut held = hold_worker(&scheduler, Some(held));
            if mode != "parent parked" {
                let wake = next();
                let Work::Resumed(frame, ResumeDelivery::Ready(_)) = &wake else { panic!("missing PC2"); };
                assert_eq!((frame.id, frame.pc.number()), (id, 2));
                assert!(frame.spills[2..].iter().all(Option::is_none));
                scheduler.enqueue(wake);
                held = hold_worker(&scheduler, Some(held));
            }
            if !matches!(mode, "parent parked" | "middle trap") {
                // PC3 observes the already completed first target through a
                // new registration; the same scoped ticket still owns both clones.
                let mut wake = next();
                let Work::Resumed(frame, ResumeDelivery::Ready(ResumeJoin::Terminal(TaskOutcome::Completed))) =
                    &mut wake else { panic!("missing PC3"); };
                assert_eq!((frame.id, frame.pc.number()), (id, 3));
                assert_eq!(probe_scope(scope), (1, true, false));
                assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 1);
                assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 1);
                let plan = frame.program.continuation(key).unwrap();
                assert_eq!(plan.sites[2].task_slot, 0);
                assert_ne!(plan.sites[0].await_id, plan.sites[2].await_id);
                let [Some(SendValue::Bool(true)), Some(SendValue::Arc(one)), Some(SendValue::Bool(true)),
                    Some(SendValue::Arc(two)), Some(SendValue::Int(23)), ..] = &frame.spills
                    else { panic!("wrong PC3 spills"); };
                assert!(owner.ptr_eq(&Arc::downgrade(one)) && Arc::ptr_eq(one, two));
                assert_eq!(owner.strong_count(), 3);
                assert!(frame.spills[5..].iter().all(Option::is_none));
                if mode == "parent ready" { assert!(cancel_resume_probe(scope)); }
                if mode == "replay" { frame.pc = plan.sites[1].pc; }
                scheduler.enqueue(wake);
                held = hold_worker(&scheduler, Some(held));
            }
            assert!(scheduler.rx.lock().unwrap().try_recv().is_err());
            held.send(()).unwrap();
            let cancelled = mode.starts_with("parent");
            let status = (0, cancelled, !cancelled && mode != "ready");
            assert_eq!(probe_resume(id), status, "{mode}");
            assert_eq!(probe_resume(scope), status);
            assert_eq!(probe_task_registry(scheduler.identity()), (0, 4, 0, 0));
            assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 0);
            assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
            assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
            assert_eq!(owner.strong_count(), 0);
            assert!(pins.iter().all(|pin| pin.strong_count() == 1));
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
    fn p01_unit_two_sites_rearm_one_ticket_and_drop_owned_spills() {
        use crate::builtins::{probe_task_registry, ResumeJoin, TaskOutcome};
        use crate::Value;
        assert!(crate::ir::TYPED_ASYNC_ENABLED);
        // Keep the shared work body. Only replace the remaining workers
        // and main so a single held worker can expose both registration gates.
        let (work, _) = include_str!("../tests/support/typed_unit_two_joins.wang.txt")
            .split_once("fn divide(").unwrap();
        let source = [work, r#"
            fn count(out: Channel<int>) -> int64 { return out.Len(); }
            fn read(out: Channel<int>) -> int { return out.Receive(); }
            fn main() {
                let owner = Arc.New(20);
                let out: Channel<int> = Channel.Create(4);
                let a = Task.Launch(done);
                let b = Task.Launch(done);
                let both = work(a, b, out, owner);
            }
        "#].concat();
        let project = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
        let key = "m0::work";
        for mode in ["ready", "cancel parked", "stale slot", "wrong payload", "cycle"] {
            let scheduler = Scheduler::new(1, Arc::default());
            let (scope, flag) = create_task_state(None, None, scheduler.identity());
            let mut vm = Vm::new(crate::host::BufferHost::default());
            vm.attach_scheduler(scheduler.clone());
            vm.mark_worker();
            vm.enter_task(Some(scope), flag);
            vm.load(project.clone(), false).unwrap();
            let held = hold_worker(&scheduler, None);
            vm.run_function(0, "main", vec![]).unwrap();
            task_finish(scope);
            let next = || scheduler.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
            let empty = || scheduler.rx.lock().unwrap().try_recv().is_err();
            let (a, b) = (next(), next());
            let task_id = |job: &Work| match job {
                Work::Ordinary(job) => job.task_id.unwrap(),
                _ => panic!("expected ordinary target"),
            };
            let (first, second) = (task_id(&a), task_id(&b));
            assert_eq!((probe_resume(first).0, probe_resume(second).0), (1, 0));
            assert!(empty());
            scheduler.enqueue(a);
            let held = hold_worker(&scheduler, Some(held));
            let wake = next();
            let Work::Resumed(frame, ResumeDelivery::Ready(ResumeJoin::Terminal(TaskOutcome::Completed))) =
                &wake else { panic!("missing first terminal"); };
            assert_eq!(frame.pc.number(), 1);
            let id = frame.id;
            let out = frame.captures[2].clone().unwrap().into_value();
            let Some(SendValue::Arc(owner)) = &frame.captures[3] else { panic!("missing owner"); };
            let owner = Arc::downgrade(owner);
            let pins = [0, 1].map(|i| Arc::downgrade(frame.targets[i].as_ref().unwrap()));
            assert_eq!(owner.strong_count(), 1);
            assert!(frame.spills.iter().all(Option::is_none));
            scheduler.enqueue(wake);
            let held = hold_worker(&scheduler, Some(held));
            task_finish(first); // stale completion cannot claim the second registration
            assert!(empty());
            assert_eq!((probe_resume(first).0, probe_resume(second).0), (0, 1));
            assert_eq!(probe_scope(scope), (1, true, false));
            assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 1);
            assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 2);
            assert_eq!(owner.strong_count(), 2); // one capture, one retained spill
            let cancelled = mode == "cancel parked";
            if cancelled {
                assert!(cancel_resume_probe(id));
                assert_eq!(probe_resume(second).0, 0);
                assert_eq!(owner.strong_count(), 0);
            }
            scheduler.enqueue(b);
            let held = hold_worker(&scheduler, Some(held));
            if !cancelled {
                let mut wake = next();
                let Work::Resumed(frame, ResumeDelivery::Ready(delivery)) = &mut wake
                    else { panic!("missing second terminal"); };
                assert_eq!((frame.id, frame.pc.number()), (id, 2));
                assert_eq!(*delivery, ResumeJoin::Terminal(TaskOutcome::Completed));
                let plan = frame.program.continuation(key).unwrap();
                assert_eq!(plan.spills.iter().map(|s| s.binding.as_str()).collect::<Vec<_>>(),
                    ["first_ok", "retained", "saved"]);
                let [Some(SendValue::Bool(true)), Some(SendValue::Arc(retained)),
                    Some(SendValue::Int(21)), ..] = &frame.spills else { panic!("wrong spills"); };
                assert!(owner.ptr_eq(&Arc::downgrade(retained)));
                assert!(frame.spills[3..].iter().all(Option::is_none));
                // Both targets completed. Retrying either synchronously would
                // incorrectly turn any of these protocol faults into success.
                match mode {
                    "stale slot" => Arc::make_mut(&mut frame.program)
                        .resumable_tasks.get_mut(key).unwrap().sites[1].task_slot = 0,
                    "wrong payload" => *delivery = ResumeJoin::ReadyI32(41),
                    "cycle" => *delivery = ResumeJoin::Cycle,
                    _ => {}
                }
                scheduler.enqueue(wake);
            }
            let held = hold_worker(&scheduler, Some(held));
            assert!(empty());
            held.send(()).unwrap();
            let status = (0, cancelled, !cancelled && mode != "ready");
            assert_eq!(probe_resume(id), status, "{mode}");
            assert_eq!(probe_resume(scope), status);
            assert_eq!(probe_task_registry(scheduler.identity()), (0, 4, 0, 0));
            assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 0);
            assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
            assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
            assert_eq!(owner.strong_count(), 0);
            assert!(pins.iter().all(|pin| pin.strong_count() == 1)); // registry only
            assert!(matches!(vm.run_function(0, "count", vec![out.clone()]).unwrap(),
                Value::Int(n) if n == 1 + i64::from(mode == "ready")));
            assert!(matches!(vm.run_function(0, "read", vec![out.clone()]).unwrap(), Value::Int(21)));
            if mode == "ready" {
                assert!(matches!(vm.run_function(0, "read", vec![out]).unwrap(), Value::Int(41)));
            }
        }

        // A stale second site must be rejected before PC1 is even registered.
        let mut stale = (*project).clone();
        stale.resumable_tasks.get_mut(key).unwrap().sites[1].task_slot = 0;
        let scheduler = Scheduler::new(1, Arc::default());
        let mut vm = Vm::new(crate::host::BufferHost::default());
        vm.attach_scheduler(scheduler.clone());
        vm.load(Arc::new(stale), false).unwrap();
        assert!(vm.run().unwrap_err().iter().any(|e| e.message.contains("invalid checked async start")));
        assert_eq!(probe_task_registry(scheduler.identity()), (0, 2, 0, 0));
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
    fn p01_unit_capacity_drains_the_discarded_call_and_releases_its_last_pin() {
        use crate::builtins::{probe_task_registry, ResumeJoin, TaskOutcome};

        assert!(crate::ir::TYPED_ASYNC_ENABLED);
        let source = include_str!("../tests/support/typed_unit_limit_drain.wang.txt");
        let program = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let scheduler = Scheduler::new(1, Arc::default());
        let mut vm = Vm::new(crate::host::BufferHost::default());
        vm.attach_scheduler(scheduler.clone());
        vm.mark_worker(); // inspect the real tickets before the host's final drain
        vm.load(program, false).unwrap();
        let held = hold_worker(&scheduler, None);
        vm.run_function(0, "main", vec![]).unwrap();
        assert_eq!(vm.host().out, "main-return\n");
        assert!(vm.host().err.is_empty());

        // The fixture checked 256 parked captures, the failed excess
        // handle, cancellation and restored Arc baseline. Only its unjoined
        // target and discarded final call should still own pending tickets.
        let records = || probe_task_registry(scheduler.identity());
        let pending = || scheduler.state.pending.load(Ordering::SeqCst);
        assert_eq!(records(), (2, 257, 0, 0));
        assert_eq!(pending(), 2);
        assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 1);
        let next = || scheduler.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
        let launch = next();
        let Work::Ordinary(job) = &launch else { panic!("missing unjoined target"); };
        let target = job.task_id.unwrap();
        assert_eq!(probe_resume(target), (1, false, false));
        assert!(scheduler.rx.lock().unwrap().try_recv().is_err());

        scheduler.enqueue(launch);
        let held = hold_worker(&scheduler, Some(held));
        assert_eq!(records(), (1, 258, 0, 0));
        assert_eq!(pending(), 1);
        assert_eq!(probe_scope(target), (0, true, true));
        assert_eq!(probe_resume(target), (0, false, false));
        let delivery = next();
        let Work::Resumed(frame, ResumeDelivery::Ready(ResumeJoin::Terminal(TaskOutcome::Completed))) =
            &delivery else { panic!("missing discarded call delivery"); };
        let last = frame.id;
        assert_eq!(frame.name, "dropped_handle");
        assert_eq!(probe_scope(last), (0, false, false));
        let [
            Some(SendValue::Handle { name, id }),
            Some(SendValue::Arc(owner)),
            Some(SendValue::Int(2)),
            None,
        ] = &frame.captures else { panic!("wrong live captures"); };
        assert_eq!(name, "Task");
        assert_eq!(*id, target);
        assert_eq!(Arc::strong_count(owner), 1);
        let owner = Arc::downgrade(owner);
        let target_slot = Arc::downgrade(frame.targets[0].as_ref().unwrap());
        assert!(scheduler.rx.lock().unwrap().try_recv().is_err());
        scheduler.enqueue(delivery);
        held.send(()).unwrap();

        let state = &scheduler.state;
        let (lock, _) = state.done.wait_timeout_while(
            state.lock.lock().unwrap(), TIMEOUT, |_| pending() != 0,
        ).unwrap();
        assert_eq!(pending(), 0, "discarded call did not drain");
        drop(lock);
        assert_eq!(probe_scope(last), (0, true, true));
        assert_eq!(probe_resume(last), (0, false, false));
        assert_eq!(records(), (0, 259, 0, 0));
        assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
        assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
        assert!(owner.upgrade().is_none());
        assert_eq!(target_slot.strong_count(), 1, "only the registry pin may remain");
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
    fn p01_unit_await_observes_only_the_named_target_after_scope_drain() {
        use crate::builtins::{probe_task_registry, task_mark_failed, ResumeJoin, TaskOutcome};
        use crate::Value;
        assert!(crate::ir::TYPED_ASYNC_ENABLED);
        let source = r#"
            fn upstream() {}
            async fn observe(target: Task, out: Channel<int32>) {
                let result = await target;
                let code: int32 = match (result) {
                    TaskOutcome.Ready() => 1,
                    TaskOutcome.Cancelled() => 2,
                    TaskOutcome.Failed() => 3
                };
                out.TrySend(code);
            }
            fn count(out: Channel<int32>) -> int64 { return out.Len(); }
            fn read(out: Channel<int32>) -> int32 { return out.Receive(); }
            fn main() {
                let target = Task.Launch(upstream);
                let out: Channel<int32> = Channel.Create(1);
                BEFORE
                let waiting = observe(target, out);
                AFTER
            }
        "#;
        let check = |before: &str, after: &str| {
            let source = source.replace("BEFORE", before).replace("AFTER", after);
            build_sources("main.wang", &[("main.wang".into(), source)]).unwrap()
        };
        let project = check("", "");
        for (mode, terminal, code) in [
            ("ready", TaskOutcome::Completed, 1),
            ("cancel target", TaskOutcome::Cancelled, 2),
            ("fail target", TaskOutcome::Failed, 3),
            ("cancel waiter", TaskOutcome::Completed, 0),
            ("cycle", TaskOutcome::Completed, 0),
            ("wrong payload", TaskOutcome::Completed, 0),
        ] {
            let scheduler = Scheduler::new(1, Arc::default());
            let (scope, flag) = create_task_state(None, None, scheduler.identity());
            let held = hold_worker(&scheduler, None);
            let mut vm = Vm::new(crate::host::BufferHost::default());
            vm.attach_scheduler(scheduler.clone());
            vm.mark_worker();
            vm.enter_task(Some(scope), flag);
            vm.load(project.clone(), false).unwrap();
            vm.run_function(0, "main", vec![]).unwrap();
            task_finish(scope);
            let next = || scheduler.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
            let launch = next();
            let Work::Ordinary(job) = &launch else { panic!("expected the upstream job"); };
            let target = job.task_id.unwrap();
            assert_eq!(probe_scope(scope), (1, true, false));
            assert_eq!(probe_resume(target).0, 1);
            // Direct capture registration must not queue a second Start.
            // The only worker is then free to run the target and our probe.
            assert!(scheduler.rx.lock().unwrap().try_recv().is_err());
            let (child, _) = create_task_state(None, Some(target), scheduler.identity());
            scheduler.enqueue(launch);
            let held = hold_worker(&scheduler, Some(held));
            assert_eq!(probe_scope(target), (1, true, false));
            assert!(scheduler.rx.lock().unwrap().try_recv().is_err());
            if terminal != TaskOutcome::Completed {
                assert!(cancel_resume_probe(child));
            }
            if terminal == TaskOutcome::Failed {
                task_mark_failed(child);
            }
            task_finish(child);
            let mut ready = next();
            let Work::Resumed(frame, ResumeDelivery::Ready(delivery)) = &mut ready
                else { panic!("expected one captured Unit result"); };
            assert_eq!(*delivery, ResumeJoin::Terminal(terminal));
            let waiting = frame.id;
            let out = frame.captures[1].clone().unwrap().into_value();
            assert_eq!(probe_resume(target).0, 0);
            assert_eq!(probe_scope(scope), (1, true, false));
            match mode {
                "cancel waiter" => assert!(cancel_resume_probe(waiting)),
                // Inject protocol faults after registration. Neither a cycle
                // nor a signed result is a nominal Unit terminal value.
                "cycle" => *delivery = ResumeJoin::Cycle,
                "wrong payload" => *delivery = ResumeJoin::ReadyI32(1),
                _ => {}
            }
            scheduler.enqueue(ready);
            held.send(()).unwrap();
            let stop = Instant::now() + TIMEOUT;
            while scheduler.state.pending.load(Ordering::SeqCst) != 0 {
                assert!(Instant::now() < stop, "Unit scope did not drain");
                std::thread::yield_now();
            }
            let status = (0, mode == "cancel waiter", matches!(mode, "cycle" | "wrong payload"));
            assert_eq!(probe_resume(waiting), status);
            assert_eq!(probe_resume(scope), status);
            assert_eq!(probe_task_registry(scheduler.identity()), (0, 4, 0, 0));
            assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
            assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
            assert!(matches!(vm.run_function(0, "count", vec![out.clone()]).unwrap(),
                Value::Int(n) if n == i64::from(code != 0)));
            if code != 0 {
                assert!(matches!(vm.run_function(0, "read", vec![out]).unwrap(),
                    Value::Int(n) if n == code));
            }
        }

        // A completed target also goes through the same ready gate.
        let early = check("Assert(target.Join());",
            "Assert(waiting.Join()); AssertEq(out.Len(), 1); AssertEq(out.Receive(), 1);");
        for stale in [false, true] {
            let mut program = (*early).clone();
            if stale {
                let plan = program.resumable_tasks.get_mut("m0::observe").unwrap();
                plan.unit_await.as_mut().unwrap().operand = plan.sites[0].await_id;
            }
            let scheduler = Scheduler::new(1, Arc::default());
            let mut vm = Vm::new(crate::host::BufferHost::default());
            vm.attach_scheduler(scheduler.clone());
            vm.load(Arc::new(program), false).unwrap();
            let result = vm.run();
            if stale {
                assert!(result.unwrap_err().iter().any(|e| e.message.contains("invalid checked async start")));
            } else {
                assert_eq!(result.unwrap(), 0);
            }
            // Stale operand metadata fails before allocating the waiter.
            assert_eq!(probe_task_registry(scheduler.identity()), (0, if stale { 1 } else { 2 }, 0, 0));
            assert!(vm.run_function(0, "observe", vec![]).is_err());
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
    fn p01_direct_async_child_runs_once_and_resumes_after_drain() {
        use crate::builtins::{ResumeJoin, TaskOutcome};
        use crate::Value;
        assert!(crate::ir::TYPED_ASYNC_ENABLED, "rebuild the isolated typed VM first");

        let source = r#"
            async fn score(n: int32) -> int32 { return EXPR; }
            async fn consume(n: int32, out: Channel<int32>) {
                let child = score(n);
                let outcome = await child;
                let result: int32 = match (outcome) {
                    TaskOutcome.Ready(value) => value,
                    TaskOutcome.Cancelled() => -1,
                    TaskOutcome.Failed() => -2,
                };
                out.TrySend(result);
            }
            fn count(out: Channel<int32>) -> int64 { return out.Len(); }
            fn read(out: Channel<int32>) -> int32 { return out.Receive(); }
            fn main() {
                let out: Channel<int32> = Channel.Create(1);
                let job = consume(ARG, out);
            }
        "#;
        for (mode, n) in [
            ("ready", i32::MIN), ("ready", 0), ("ready", i32::MAX),
            ("cancel child", 7), ("fail child", 0), ("cancel waiter", 9), ("capacity", 8),
        ] {
            let body = if mode == "fail child" { "n / n" } else { "n" };
            let text = source.replace("EXPR", body).replace("ARG", &n.to_string());
            let project = build_sources("main.wang", &[("main.wang".into(), text)]).unwrap();
            let scheduler = Scheduler::new(1, Arc::default());
            let mut vm = Vm::new(crate::host::BufferHost::default());
            vm.attach_scheduler(scheduler.clone());
            vm.mark_worker(); // the harness controls drain, not run_function
            vm.load(project.clone(), false).unwrap();
            let held = hold_worker(&scheduler, None);
            vm.run_function(0, "main", vec![]).unwrap();
            let next = || scheduler.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
            let launch = next();
            let Work::Resumed(frame, ResumeDelivery::Start) = &launch else { panic!("consumer not queued"); };
            let parent = frame.id;
            assert_eq!(frame.name, "consume");
            let out = frame.captures[1].clone().unwrap().into_value();
            assert!(vm.run_function(0, "score", vec![Value::Int(1)]).is_err());
            assert!(vm.run_function(0, "consume", vec![Value::Int(1), out.clone()]).is_err());
            assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 1);

            let mut reserved = Vec::new();
            if mode == "capacity" {
                for _ in 1..crate::ir::MAX_RESUMABLE_TASKS {
                    let (id, cancel) = create_task_state(None, None, scheduler.identity());
                    reserved.push(scheduler.prepare_resume(
                        project.clone(), 0, "score".into(),
                        std::array::from_fn(|_| None), std::array::from_fn(|_| None),
                        id, cancel,
                    ).unwrap());
                }
            }
            scheduler.enqueue(launch);
            let mut held = hold_worker(&scheduler, Some(held));
            if mode != "capacity" {
                let start = next();
                let Work::Resumed(frame, ResumeDelivery::Start) = &start else { panic!("child not queued"); };
                let child = frame.id;
                assert_eq!(frame.name, "score");
                assert_eq!(probe_scope(parent), (1, false, false));
                assert_eq!(probe_resume(child).0, 1);
                assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 2);
                let (descendant, _) = create_task_state(None, Some(child), scheduler.identity());
                if mode == "cancel child" {
                    assert!(cancel_resume_probe(child));
                }
                scheduler.enqueue(start);
                held = hold_worker(&scheduler, Some(held));
                assert_eq!(probe_scope(child), (1, true, false));
                assert_eq!(probe_resume(child).0, 1);
                assert!(scheduler.rx.lock().unwrap().try_recv().is_err());
                assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 1);
                task_finish(descendant);
                assert_eq!(probe_scope(child), (0, true, true));
            }
            for frame in reserved {
                frame.discard(false);
            }
            let ready = next();
            let Work::Resumed(frame, ResumeDelivery::Ready(result)) = &ready else { panic!("missing result"); };
            assert_eq!(frame.id, parent);
            let expected = match mode {
                "cancel child" => ResumeJoin::Terminal(TaskOutcome::Cancelled),
                "fail child" | "capacity" => ResumeJoin::Terminal(TaskOutcome::Failed),
                _ => ResumeJoin::ReadyI32(n),
            };
            assert_eq!(*result, expected);
            assert_eq!(probe_scope(parent), (0, false, false));
            if mode == "cancel waiter" {
                assert!(cancel_resume_probe(parent));
            }
            scheduler.enqueue(ready);
            held.send(()).unwrap();
            let stop = Instant::now() + TIMEOUT;
            while scheduler.state.pending.load(Ordering::SeqCst) != 0 {
                assert!(Instant::now() < stop, "typed scope did not drain");
                std::thread::yield_now();
            }
            assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
            assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
            assert_eq!(probe_scope(parent), (0, true, true));
            assert_eq!(probe_resume(parent), (
                0, matches!(mode, "cancel child" | "cancel waiter"), matches!(mode, "fail child" | "capacity")
            ));
            let emitted = mode != "cancel waiter";
            assert!(matches!(vm.run_function(0, "count", vec![out.clone()]).unwrap(),
                Value::Int(count) if count == i64::from(emitted)));
            if emitted {
                let expected = match mode {
                    "cancel child" => -1,
                    "fail child" | "capacity" => -2,
                    _ => i64::from(n),
                };
                assert!(matches!(vm.run_function(0, "read", vec![out]).unwrap(),
                    Value::Int(value) if value == expected));
            }
        }
    }

    #[test]
    fn p01_vm_join_delivery_cannot_fall_back_or_be_replayed() {
        use crate::{ast::Stmt, checker::Res, ir::Code, Value};

        let source = r#"
            async fn worker(first: Task, last: Task, owner: Arc<int64>, output: Channel<int64>) {
                let a = await first.Join();
                let held = owner.Clone();
                let b = await last.Join();
                let extra = true;
                if a && b && extra { output.TrySend(held.Get()); }
            }
            fn declare(first: Task, last: Task, owner: Arc<int64>, output: Channel<int64>) {
                Task.LaunchResumable(worker, first, last, owner, output);
            }
            ORDINARY_JOIN
            fn output() -> Channel<int64> { return Channel.Create(1); }
            fn count(output: Channel<int64>) -> int64 { return output.Len(); }
            fn main() {}
        "#;
        // The guarded dialect rejects a synchronous async declaration.
        // Keep the direct Join control there and the legacy await control
        // in default builds; neither is a resumed VM.
        let ordinary = if crate::ir::TYPED_ASYNC_ENABLED {
            "fn ordinary(target: Task) -> bool { return target.Join(); }"
        } else {
            "async fn ordinary(target: Task) -> bool { return await target.Join(); }"
        };
        let text = source.replace("ORDINARY_JOIN", ordinary);
        let base = build_sources("main.wang", &[("main.wang".into(), text)]).unwrap();
        let key = "m0::worker";
        for fault in ["none", "wrong ID", "sync", "missing", "replay"] {
            // Inject a stale plan or body *after* checking. Both targets
            // finish normally, so a silent blocking retry would succeed.
            let mut project = (*base).clone();
            let sites = &mut project.resumable_tasks.get_mut(key).unwrap().sites;
            let id = sites[1].await_id;
            match fault {
                "none" => {}
                "wrong ID" => sites[1].await_id = sites[0].await_id,
                "sync" => {
                    let Res::Compute { op } = &mut project.resolutions[id as usize] else {
                        panic!("expected a checked await");
                    };
                    op.code = Code::AwaitSync;
                }
                "missing" | "replay" => {
                    let worker = project.functions.get_mut(key).unwrap();
                    let stmts = &mut worker.body.as_mut().unwrap().stmts;
                    let (src, dst) = if fault == "missing" { (3, 2) } else { (2, 3) };
                    let Stmt::Let { init: replacement, .. } = stmts[src].clone() else { unreachable!() };
                    let Stmt::Let { init, .. } = &mut stmts[dst] else { unreachable!() };
                    *init = replacement;
                    worker.statements = Default::default();
                }
                _ => unreachable!(),
            }
            let scheduler = Scheduler::new(1, Arc::default());
            let mut vm = Vm::new(crate::host::BufferHost::default());
            vm.attach_scheduler(scheduler.clone());
            vm.mark_worker(); // the harness, not run_function, drives the two target gates
            vm.load(Arc::new(project), false).unwrap();
            let output = vm.run_function(0, "output", vec![]).unwrap();
            let owner = Arc::new(Mutex::new(Shared::Int(17)));
            let new_task = |parent| create_task_state(None, parent, scheduler.identity());
            let (parent, flag) = new_task(None);
            let first = new_task(None).0;
            let last = new_task(None).0;
            let target = resume_target(&task_object(last), scheduler.identity(), 0, Span::default()).unwrap();
            vm.enter_task(Some(parent), flag);
            vm.run_function(0, "declare", vec![
                task_object(first), task_object(last), Value::Arc(owner.clone()), output.clone(),
            ]).unwrap();
            task_finish(parent);
            task_finish(first);
            let (send, recv) = mpsc::channel();
            scheduler.enqueue(Work::Probe(Box::new(move || send.send(()).unwrap())));
            recv.recv_timeout(TIMEOUT).unwrap();
            assert_eq!(probe_resume(last).0, 1);
            assert_eq!(probe_scope(parent), (1, true, false));
            assert_eq!(Arc::strong_count(&owner), 3); // observer, capture and spill
            task_finish(last);
            scheduler.wait();
            let failed = fault != "none";
            assert_eq!(probe_resume(parent), (0, false, failed), "{fault}");
            assert_eq!(probe_scope(parent), (0, true, true));
            assert_eq!(probe_resume(last), (0, false, false));
            assert_eq!(Arc::strong_count(&target), 2); // registry and observer
            assert_eq!(Arc::strong_count(&owner), 1);
            assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
            assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
            assert!(matches!(vm.run_function(0, "count", vec![output]).unwrap(),
                Value::Int(n) if n == i64::from(!failed)));
            assert!(matches!(vm.run_function(0, "ordinary", vec![task_object(last)]).unwrap(),
                Value::Bool(true)));
        }
    }

    // Inspect the actual queue while its sole worker is held, then put the
    // exact item back. No production observation hook or timing race.
    #[test]
    fn p01_resume_outcome_survives_registration_and_scope_drain() {
        use crate::builtins::{task_mark_failed, ResumeJoin, TaskOutcome};

        let source = r#"
            async fn worker(target: Task, expected: bool) {
                let ready = await target.Join();
                if ready != expected { Panic("wrong Join projection"); }
            }
            fn declare(target: Task, expected: bool) {
                Task.LaunchResumable(worker, target, expected);
            }
            fn main() {}
        "#;
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        for result in [
            ResumeJoin::Terminal(TaskOutcome::Completed),
            ResumeJoin::Terminal(TaskOutcome::Cancelled),
            ResumeJoin::Terminal(TaskOutcome::Failed),
            ResumeJoin::Cycle,
        ] {
            for already_ready in [false, true] {
                let scheduler = Scheduler::new(1, Arc::default());
                let new_task = |parent| create_task_state(None, parent, scheduler.identity());
                let target = new_task(None).0;
                let cycle = result == ResumeJoin::Cycle;
                let (waiting, cancel) = new_task(cycle.then_some(target));
                let object = task_object(target);
                let slot = resume_target(&object, scheduler.identity(), 0, Span::default()).unwrap();
                let expected = matches!(result, ResumeJoin::Terminal(TaskOutcome::Completed));
                let captures = [
                    Some(SendValue::from_value(&object).unwrap()),
                    Some(SendValue::from_value(&crate::Value::Bool(expected)).unwrap()),
                    None,
                    None,
                ];
                let frame = scheduler.prepare_resume(
                    project.clone(), 0, "worker".into(), captures,
                    [Some(slot.clone()), None, None, None], waiting, cancel,
                ).unwrap();

                let (arrived, held) = mpsc::channel();
                let (release, resume) = mpsc::channel();
                scheduler.enqueue(Work::Probe(Box::new(move || {
                    arrived.send(()).unwrap();
                    resume.recv_timeout(TIMEOUT).unwrap();
                })));
                held.recv_timeout(TIMEOUT).unwrap();
                let publish = || {
                    if cycle {
                        // This ancestor must remain incomplete until the
                        // waiting child runs, even after its body returns.
                        task_finish(target);
                        assert_eq!(probe_scope(target), (1, true, false));
                        return;
                    }
                    let child = new_task(Some(target)).0;
                    task_finish(target);
                    assert_eq!(probe_scope(target), (1, true, false));
                    assert!(scheduler.rx.lock().unwrap().try_recv().is_err());
                    if !expected {
                        assert!(cancel_resume_probe(child));
                    }
                    if result == ResumeJoin::Terminal(TaskOutcome::Failed) {
                        task_mark_failed(child); // failure outranks cancellation
                    }
                    task_finish(child);
                    assert_eq!(probe_scope(target), (0, true, true));
                };
                if already_ready { publish(); }
                register_resume(slot, waiting, frame);
                if !already_ready {
                    assert_eq!(probe_resume(target).0, usize::from(!cycle));
                    publish();
                }
                let item = scheduler.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
                match &item {
                    Work::Resumed(_, ResumeDelivery::Ready(delivery)) => assert_eq!(*delivery, result),
                    _ => panic!("expected exactly one queued Join"),
                }
                assert_eq!(probe_resume(target).0, 0);
                assert_eq!(probe_scope(waiting), (0, false, false));
                assert!(scheduler.rx.lock().unwrap().try_recv().is_err());
                scheduler.enqueue(item);
                release.send(()).unwrap();
                scheduler.wait();
                assert_eq!(probe_resume(waiting), (0, false, false));
                assert_eq!(probe_scope(waiting), (0, true, true));
                assert_eq!(probe_scope(target), (0, true, true));
                assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
                assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
            }
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "ordinary Task fixture is run by the private harness with a process watchdog"]
    fn private_ordinary_task_lifecycle_vm_baseline() {
        fn snapshot(scheduler: &Scheduler) -> (usize, usize, usize) {
            let (running, terminal, _, _) = crate::builtins::probe_task_registry(scheduler.identity());
            (scheduler.state.pending.load(Ordering::SeqCst), running, terminal)
        }

        struct Observer {
            scheduler: Arc<Scheduler>,
            held: Vec<(usize, usize, usize)>,
            scope_links: Vec<(usize, usize)>,
            stdout: String,
            stderr: String,
        }

        impl crate::Host for Observer {
            fn print(&mut self, text: &str) {
                self.stdout.push_str(text);
                if text == "task-lifecycle-held\n" {
                    self.held.push(snapshot(&self.scheduler));
                } else if matches!(text, "task-scope-held\n" | "task-scope-leaf-finished\n") {
                    let (_, _, live, terminal) = crate::builtins::probe_task_registry(self.scheduler.identity());
                    self.scope_links.push((live, terminal));
                }
            }

            fn eprint(&mut self, text: &str) { self.stderr.push_str(text); }
            fn now_ms(&mut self) -> i64 { 0 } // this Wang program does not use time
        }

        let scheduler = Scheduler::new(1, Arc::default());
        let mut vm = Vm::new(Observer {
            scheduler: scheduler.clone(),
            held: Vec::new(),
            scope_links: Vec::new(),
            stdout: String::new(),
            stderr: String::new(),
        });
        vm.attach_scheduler(scheduler.clone());
        let name = "ordinary_task_lifecycle.wang";
        let source = include_str!("../tests/fixtures/ordinary_task_lifecycle.wang");
        let project = build_sources(name, &[(name.into(), source.into())]).unwrap();
        vm.load(project, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        let host = vm.host();
        assert_eq!(host.stdout, "task-lifecycle-held\ntask-lifecycle-return\n");
        assert!(host.stderr.is_empty(), "{}", host.stderr);
        assert_eq!(host.held, [(1, 1, 0)]);
        assert_eq!(snapshot(&scheduler), (0, 0, 129));

        // A live ancestor remains attached while a completed leaf alias is
        // already observable. Both samples are held by source-owned channels.
        let scoped = Scheduler::new(4, Arc::default());
        let mut vm = Vm::new(Observer {
            scheduler: scoped.clone(),
            held: Vec::new(),
            scope_links: Vec::new(),
            stdout: String::new(),
            stderr: String::new(),
        });
        vm.attach_scheduler(scoped.clone());
        let name = "ordinary_task_scope_edges.wang";
        let source = include_str!("../tests/fixtures/ordinary_task_scope_edges.wang");
        let project = build_sources(name, &[(name.into(), source.into())]).unwrap();
        vm.load(project, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        let host = vm.host();
        assert_eq!(host.stdout, "task-scope-held\ntask-scope-leaf-finished\ntask-scope-return\n");
        assert_eq!(host.scope_links, [(2, 0), (1, 0)]);
        assert_eq!(scoped.state.pending.load(Ordering::SeqCst), 0);
        assert_eq!(crate::builtins::probe_task_registry(scoped.identity()), (0, 7, 0, 0));
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn local_deadline_single_worker_owns_start_pending_and_ready_cancellation() {
        let program = build_sources("main.wang", &[("main.wang".into(), r#"
            async fn worker(ms: int32, output: Channel<int64>, owner: Arc<int64>) {
                let d = Task.AfterMs(ms);
                let ready = await d.Join();
                if ready { output.TrySend(owner.Get()); }
            }
            fn declare(ms: int32, output: Channel<int64>, owner: Arc<int64>) {
                Task.LaunchResumable(worker, ms, output, owner);
            }
            fn output() -> Channel<int64> { return Channel.Create(1); }
            fn count(output: Channel<int64>) -> int64 { return output.Len(); }
            fn main() {}
        "#.into())]).unwrap();

        for phase in ["before-start", "pending", "ready"] {
            let scheduler = Scheduler::new(1, Arc::default());
            let mut vm = Vm::new(crate::host::BufferHost::default());
            vm.load(program.clone(), false).unwrap();
            let output = vm.run_function(0, "output", Vec::new()).unwrap();
            let owner = Arc::new(Mutex::new(Shared::Int(17)));
            let (parent, _) = create_task_state(None, None, scheduler.identity());
            let (waiter, cancel) = create_task_state(None, Some(parent), scheduler.identity());
            task_finish(parent);
            let delay = if phase == "ready" { 0 } else { 60000 };
            let captures = [
                Some(SendValue::Int(delay)), Some(SendValue::from_value(&output).unwrap()),
                Some(SendValue::Arc(owner.clone())), None,
            ];
            let mut frame = scheduler.prepare_resume(
                program.clone(), 0, "worker".into(), captures, std::array::from_fn(|_| None), waiter, cancel,
            ).unwrap();

            let (entered, held) = mpsc::channel();
            let (release, proceed) = mpsc::channel();
            let block_worker = move || {
                entered.send(()).unwrap();
                proceed.recv_timeout(TIMEOUT).unwrap();
            };
            match phase {
                "before-start" => {
                    scheduler.enqueue(Work::Probe(Box::new(block_worker)));
                    held.recv_timeout(TIMEOUT).unwrap();
                    frame.begin();
                    assert_eq!(probe_scope(waiter), (0, false, false));
                    assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 1);
                }
                "pending" => {
                    frame.begin();
                    scheduler.enqueue(Work::Probe(Box::new(block_worker)));
                    held.recv_timeout(TIMEOUT).unwrap();
                    assert_eq!(probe_scope(waiter), (1, false, false));
                    assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 2);
                }
                "ready" => {
                    let (prepared, start_computed) = mpsc::channel();
                    let (create_timer, start_released) = mpsc::channel();
                    frame.after_step = Some((0, prepared, start_released));
                    frame.begin();
                    start_computed.recv_timeout(TIMEOUT).unwrap();
                    assert_eq!(probe_scope(waiter), (0, false, false));
                    scheduler.enqueue(Work::Probe(Box::new(block_worker)));
                    create_timer.send(()).unwrap();
                    held.recv_timeout(TIMEOUT).unwrap();
                    // The timer publishes its handoff before releasing its
                    // ticket. The other worker gate still prevents delivery.
                    let stop = Instant::now() + TIMEOUT;
                    while scheduler.state.pending.load(Ordering::SeqCst) != 1 {
                        assert!(Instant::now() < stop, "deadline never reached ready");
                        std::thread::yield_now();
                    }
                    assert_eq!(probe_scope(waiter), (0, false, false));
                }
                _ => unreachable!(),
            }
            assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
            assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 1);
            assert!(cancel_resume_probe(parent));
            release.send(()).unwrap();
            let stop = Instant::now() + TIMEOUT;
            while scheduler.state.pending.load(Ordering::SeqCst) != 0 {
                assert!(Instant::now() < stop, "deadline/frame failed to drain");
                std::thread::yield_now();
            }
            assert_eq!(probe_resume(waiter), (0, true, false));
            assert_eq!(probe_resume(parent), (0, true, false));
            assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
            assert_eq!(Arc::strong_count(&owner), 1);
            let registered = if phase == "before-start" { 2 } else { 3 };
            assert_eq!(crate::builtins::probe_task_registry(scheduler.identity()), (0, registered, 0, 0));
            assert!(matches!(vm.run_function(0, "count", vec![output]).unwrap(), crate::value::Value::Int(0)));
        }
    }

    // The harness owns all three terminal events and never calls a blocking
    // Wang Join (which may grow the pool). A queued probe therefore proves that
    // the *one* existing worker got back to the queue while the frame was dormant.
    fn check_cancel_at(pc: usize, point: &str, inherited: bool) {
        let scheduler = Scheduler::new(1, Arc::default());
        let program = build_sources(
            "main.wang",
            &[(
                "main.wang".into(),
                r#"
            async fn worker(first: Task, second: Task, third: Task, owner: Arc<int>) {
                let a = await first.Join();
                let held1 = owner.Clone();
                let b = await second.Join();
                let held2 = owner.Clone();
                let c = await third.Join();
                let consumed = held1.Get() + held2.Get();
            }
            fn declare(first: Task, second: Task, third: Task, owner: Arc<int>) {
                Task.LaunchResumable(worker, first, second, third, owner);
            }
            fn main() {}
        "#
                .into(),
            )],
        )
        .unwrap();
        let ids: [i64; 3] =
            std::array::from_fn(|_| create_task_state(None, None, scheduler.identity()).0);
        let parent = inherited.then(|| create_task_state(None, None, scheduler.identity()).0);
        let (waiting, cancel) = create_task_state(None, parent, scheduler.identity());
        if let Some(parent) = parent {
            task_finish(parent);
            assert_eq!(probe_scope(parent), (1, true, false));
        }
        let cancel_handle = parent.unwrap_or(waiting);
        let owner = Arc::new(Mutex::new(Shared::Int(11)));
        let captures = std::array::from_fn(|i| {
            if i < ids.len() {
                Some(SendValue::from_value(&task_object(ids[i])).unwrap())
            } else {
                Some(SendValue::Arc(owner.clone()))
            }
        });
        let targets = std::array::from_fn(|i| {
            ids.get(i).map(|id| {
                resume_target(&task_object(*id), scheduler.identity(), 0, Span::default()).unwrap()
            })
        });
        let first = targets[0].as_ref().unwrap().clone();
        let mut frame = scheduler
            .prepare_resume(
                program,
                0,
                "worker".into(),
                captures,
                targets,
                waiting,
                cancel,
            )
            .unwrap();
        let (arrived, arrive) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let mut barrier = Some((arrived, released));
        if point == "after-delivery" {
            let (a, r) = barrier.take().unwrap();
            frame.after_step = Some((pc + 1, a, r));
        }
        register_resume(first, waiting, frame);

        let mut completed = [false; 3];
        for i in 0..pc {
            task_finish(ids[i]);
            completed[i] = true;
            let (sender, witness) = mpsc::channel();
            scheduler.enqueue(Work::Probe(Box::new(move || sender.send(()).unwrap())));
            witness.recv_timeout(TIMEOUT).unwrap();
            assert_eq!(probe_resume(ids[i + 1]).0, 1);
        }
        assert_eq!(probe_resume(ids[pc]).0, 1);
        assert_eq!(Arc::strong_count(&owner), 2 + pc);
        assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 1);
        assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 1);
        assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);

        match point {
            "dormant" => assert!(cancel_resume_probe(cancel_handle)),
            "complete" => {
                task_finish(ids[pc]);
                completed[pc] = true;
            }
            "ready" => {
                let (a, r) = barrier.take().unwrap();
                scheduler.enqueue(Work::Probe(Box::new(move || {
                    a.send(()).unwrap();
                    r.recv_timeout(TIMEOUT).unwrap();
                })));
                arrive.recv_timeout(TIMEOUT).unwrap();
                task_finish(ids[pc]);
                completed[pc] = true;
                assert_eq!(probe_resume(ids[pc]).0, 0);
                assert!(cancel_resume_probe(cancel_handle));
                release.send(()).unwrap();
            }
            "after-delivery" => {
                task_finish(ids[pc]);
                completed[pc] = true;
                arrive.recv_timeout(TIMEOUT).unwrap();
                assert_eq!(Arc::strong_count(&owner), 2 + (pc + 1).min(2));
                if pc + 1 < ids.len() {
                    assert_eq!(probe_resume(ids[pc + 1]).0, 0);
                }
                assert!(cancel_resume_probe(cancel_handle));
                release.send(()).unwrap();
            }
            _ => panic!("unknown cancellation probe"),
        }
        let deadline = Instant::now() + TIMEOUT;
        while scheduler.state.pending.load(Ordering::SeqCst) != 0 {
            assert!(Instant::now() < deadline, "pending ticket failed to drain");
            std::thread::yield_now();
        }
        let cancelled = point != "complete";
        assert_eq!(probe_resume(waiting), (0, cancelled, false));
        if let Some(parent) = parent {
            assert_eq!(probe_scope(parent), (0, true, true));
            assert_eq!(probe_resume(parent), (0, cancelled, false));
        }
        assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
        assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
        assert_eq!(Arc::strong_count(&owner), 1);
        for (i, id) in ids.into_iter().enumerate() {
            assert_eq!(probe_resume(id).0, 0);
            if !completed[i] {
                task_finish(id);
            }
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum BranchTest {
        Single,
        Sequence,
        Nested,
    }

    fn check_branch(take_true: bool, point: &str, shape: BranchTest) {
        let scheduler = Scheduler::new(1, Arc::default());
        let source = r#"
                fn must(value: bool) { if !value { Panic("invalid branch delivery"); } }
                async fn worker(first: Task, left: Task, right: Task, owner: Arc<int>) {
                    let a = await first.Join();
                    let held = owner.Clone();
                    if a {
                        let left_ready = await left.Join();
                        let local = held.Clone();
                        must(left_ready);
                        must(local.Get() == 11);
                    } else {
                        let right_ready = await right.Join();
                        let local = held.Clone();
                        must(right_ready);
                        must(local.Get() == 11);
                    }
                    let final_result = await first.Join();
                    must(final_result == a);
                    must(held.Get() == 11);
                }
                fn declare(first: Task, left: Task, right: Task, owner: Arc<int>) {
                    Task.LaunchResumable(worker, first, left, right, owner);
                }
                fn main() {}
        "#;
        let source = if shape == BranchTest::Sequence {
            source.replace(
                "let final_result =",
                r#"
                let joined = await first.Join();
                let through = owner.Clone();
                if !joined {
                    let chosen = await left.Join();
                    let local = through.Clone();
                    must(chosen && local.Get() == 11);
                } else {
                    let chosen = await right.Join();
                    let local = through.Clone();
                    must(chosen && local.Get() == 11);
                }
                let final_result =
            "#,
            )
        } else if shape == BranchTest::Nested {
            source.replace(
                "let left_ready = await left.Join();",
                r#"
                    let left_ready = await left.Join();
                    let across_inner = 23;
                    if left_ready {
                        let inner = await right.Join();
                        let nested_owned = held.Clone();
                        must(inner && across_inner == 23 && nested_owned.Get() == 11);
                    } else {
                        let inner = await first.Join();
                        Panic("wrong nested arm");
                    }
                    let nested_join = await first.Join();
                    must(nested_join && across_inner == 23);
                "#,
            )
        } else {
            source.into()
        };
        let program = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
        let ids: [i64; 3] =
            std::array::from_fn(|_| create_task_state(None, None, scheduler.identity()).0);
        let parent = create_task_state(None, None, scheduler.identity()).0;
        let (waiting, cancel) = create_task_state(None, Some(parent), scheduler.identity());
        task_finish(parent);
        let owner = Arc::new(Mutex::new(Shared::Int(11)));
        let captures = std::array::from_fn(|i| {
            Some(if let Some(id) = ids.get(i) {
                SendValue::from_value(&task_object(*id)).unwrap()
            } else {
                SendValue::Arc(owner.clone())
            })
        });
        let targets = std::array::from_fn(|i| {
            ids.get(i).map(|id| {
                resume_target(&task_object(*id), scheduler.identity(), 0, Span::default()).unwrap()
            })
        });
        let first = targets[0].as_ref().unwrap().clone();
        let mut frame = scheduler
            .prepare_resume(
                program,
                0,
                "worker".into(),
                captures,
                targets,
                waiting,
                cancel,
            )
            .unwrap();
        let selected = if take_true { 1 } else { 2 };
        let other = if take_true { 2 } else { 1 };
        let (arrive_send, arrive) = mpsc::channel();
        let (release, released) = mpsc::channel();
        if point == "after-arm" {
            let pc = match shape {
                BranchTest::Single => selected + 1,
                BranchTest::Sequence => other + 4,
                BranchTest::Nested => 3,
            };
            frame.after_step = Some((pc, arrive_send, released));
        }
        register_resume(first, waiting, frame);
        if !take_true {
            assert!(cancel_resume_probe(ids[0]));
        }
        task_finish(ids[0]);

        let (sender, witness) = mpsc::channel();
        scheduler.enqueue(Work::Probe(Box::new(move || sender.send(()).unwrap())));
        witness.recv_timeout(TIMEOUT).unwrap();
        assert_eq!(probe_resume(ids[selected]).0, 1);
        assert_eq!(probe_resume(ids[other]).0, 0);
        assert_eq!(probe_scope(parent), (1, true, false));
        assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
        assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 1);
        assert_eq!(Arc::strong_count(&owner), 3);
        let (current, owned) = if shape != BranchTest::Single {
            task_finish(ids[selected]);
            // First witness follows the completed arm. The next witness also
            // follows the already-ready convergence and its new subscription.
            for _ in 0..2 {
                let (sender, witness) = mpsc::channel();
                scheduler.enqueue(Work::Probe(Box::new(move || sender.send(()).unwrap())));
                witness.recv_timeout(TIMEOUT).unwrap();
            }
            assert_eq!(probe_resume(ids[selected]).0, 0);
            assert_eq!(probe_resume(ids[other]).0, 1);
            assert_eq!(probe_scope(parent), (1, true, false));
            assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
            assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 1);
            let owned = if shape == BranchTest::Sequence { 4 } else { 3 };
            assert_eq!(Arc::strong_count(&owner), owned);
            (other, owned)
        } else {
            (selected, 3)
        };
        match point {
            "dormant" => assert!(cancel_resume_probe(parent)),
            "complete" => task_finish(ids[current]),
            "after-arm" => {
                task_finish(ids[current]);
                arrive.recv_timeout(TIMEOUT).unwrap();
                assert_eq!(
                    Arc::strong_count(&owner),
                    owned,
                    "arm local must drop before convergence"
                );
                assert!(cancel_resume_probe(parent));
                release.send(()).unwrap();
            }
            _ => panic!("unknown branch checkpoint"),
        }

        let deadline = Instant::now() + TIMEOUT;
        while scheduler.state.pending.load(Ordering::SeqCst) != 0 {
            assert!(Instant::now() < deadline, "branch ticket failed to drain");
            std::thread::yield_now();
        }
        let cancelled = point != "complete";
        assert_eq!(probe_resume(waiting), (0, cancelled, false));
        assert_eq!(probe_resume(parent), (0, cancelled, false));
        assert_eq!(probe_scope(parent), (0, true, true));
        assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
        assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
        assert_eq!(Arc::strong_count(&owner), 1);
        assert_eq!(probe_resume(ids[selected]).0, 0);
        assert_eq!(probe_resume(ids[other]).0, 0);
        if point == "dormant" {
            task_finish(ids[current]);
        }
        if shape == BranchTest::Single {
            task_finish(ids[other]);
        }
    }

    #[test]
    fn single_worker_conditionally_rearms_without_leaking_arm_locals_or_scope() {
        for take_true in [true, false] {
            for point in ["dormant", "after-arm", "complete"] {
                check_branch(take_true, point, BranchTest::Single);
                check_branch(take_true, point, BranchTest::Sequence);
            }
        }
    }

    #[test]
    fn counted_iteration_uses_one_repeat_pc_and_cancels_without_a_worker_lease() {
        for point in ["dormant", "before-rearm", "before-guarded-exit"] {
            let scheduler = Scheduler::new(1, Arc::default());
            let before_dispatch = point != "dormant";
            let guarded = point == "before-guarded-exit";
            let source = r#"
                fn must(value: bool) { if !value { Panic("invalid counted delivery"); } }
                async fn worker(first: Task, step: Task, exit: Task, owner: Arc<int>) {
                    let a = await first.Join();
                    let held = owner.Clone();
                    var sum = 0;
                    for i in 0..8 {
                        let ready = await step.Join();
                        let local = held.Clone();
                        sum += local.Get();
                        must(ready && i >= 0 && local.Get() == 11 && sum >= 11);
                    }
                    let done = await exit.Join();
                    Panic("cancelled counted task reached exit");
                }
                fn declare(first: Task, step: Task, exit: Task, owner: Arc<int>) {
                    Task.LaunchResumable(worker, first, step, exit, owner);
                }
                fn main() {}
            "#;
            let source = if guarded {
                source.replace(
                    "must(ready && i >= 0 && local.Get() == 11 && sum >= 11);",
                    "must(ready && i >= 0 && local.Get() == 11 && sum >= 11); if i == 0 { break; }",
                )
            } else {
                source.into()
            };
            let program = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
            let plan = program.continuation("m0::worker").unwrap();
            assert_eq!(plan.sites.len(), 3, "do not unroll the continuation");
            let site = &plan.sites[1];
            let counter = plan.counted_loop.as_ref().unwrap();
            assert_eq!(counter.trips, 8);
            assert_eq!(counter.break_at.is_some(), guarded);
            assert!(
                matches!(site.edge, crate::ir::ResumeEdge::Repeat { again, exit }
                if again == site.pc && exit == plan.sites[2].pc)
            );
            assert_ne!(site.incoming_mask & (1 << counter.slot), 0);
            assert_eq!(site.outgoing_mask & (1 << counter.slot), 0);
            let accumulator = plan.spills.iter().position(|spill| spill.mutable).unwrap();
            assert_eq!(site.writeback_mask, 1 << accumulator);
            assert_ne!(
                site.incoming_mask & site.outgoing_mask & (1 << accumulator),
                0
            );

            let ids: [i64; 3] =
                std::array::from_fn(|_| create_task_state(None, None, scheduler.identity()).0);
            let parent = create_task_state(None, None, scheduler.identity()).0;
            let (waiting, cancel) = create_task_state(None, Some(parent), scheduler.identity());
            task_finish(parent);
            let owner = Arc::new(Mutex::new(Shared::Int(11)));
            let captures = std::array::from_fn(|i| {
                Some(match ids.get(i) {
                    Some(id) => SendValue::from_value(&task_object(*id)).unwrap(),
                    None => SendValue::Arc(owner.clone()),
                })
            });
            let targets = std::array::from_fn(|i| {
                ids.get(i).map(|id| {
                    resume_target(&task_object(*id), scheduler.identity(), 0, Span::default())
                        .unwrap()
                })
            });
            let first = targets[0].as_ref().unwrap().clone();
            let mut frame = scheduler
                .prepare_resume(
                    program,
                    0,
                    "worker".into(),
                    captures,
                    targets,
                    waiting,
                    cancel,
                )
                .unwrap();
            let (arrived, arrive) = mpsc::channel();
            let (release, released) = mpsc::channel();
            if before_dispatch {
                frame.after_step = Some((2, arrived, released));
            }
            register_resume(first, waiting, frame);
            task_finish(ids[0]);
            let (sender, witness) = mpsc::channel();
            scheduler.enqueue(Work::Probe(Box::new(move || sender.send(()).unwrap())));
            witness.recv_timeout(TIMEOUT).unwrap();
            assert_eq!(probe_resume(ids[1]).0, 1);
            assert_eq!(probe_scope(parent), (1, true, false));
            assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 1);
            assert_eq!(Arc::strong_count(&owner), 3);
            if before_dispatch {
                task_finish(ids[1]);
                arrive.recv_timeout(TIMEOUT).unwrap();
                assert_eq!(
                    Arc::strong_count(&owner),
                    3,
                    "iteration local must be clean before rearm"
                );
            }
            assert!(cancel_resume_probe(parent));
            if before_dispatch {
                release.send(()).unwrap();
            }

            let deadline = Instant::now() + TIMEOUT;
            while scheduler.state.pending.load(Ordering::SeqCst) != 0 {
                assert!(Instant::now() < deadline, "counted ticket failed to drain");
                std::thread::yield_now();
            }
            assert_eq!(probe_resume(waiting), (0, true, false));
            assert_eq!(probe_resume(parent), (0, true, false));
            assert_eq!(probe_resume(ids[1]).0, 0);
            assert_eq!(probe_resume(ids[2]).0, 0);
            assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
            assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
            assert_eq!(Arc::strong_count(&owner), 1);
            if !before_dispatch {
                task_finish(ids[1]);
            }
            task_finish(ids[2]);
        }
    }


    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn private_deadlines_feed_the_vm_task_scope_and_resume_queue() {
        let scheduler = Scheduler::new(1, Arc::default());
        let project = build_sources(
            "main.wang",
            &[(
                "main.wang".into(),
                r#"
            async fn worker(due: Task) {
                let ready = await due.Join();
                if ready { Panic("an inherited-cancelled timer delivered success"); }
            }
            fn declare(due: Task) { Task.LaunchResumable(worker, due); }
            fn main() {}
        "#
                .into(),
            )],
        )
        .unwrap();
        let owner = create_task_state(None, None, scheduler.identity()).0;
        let long = scheduler.schedule_deadline(Some(owner), Instant::now() + Duration::from_secs(60), None);
        let (waiter, cancel) = create_task_state(None, None, scheduler.identity());
        let value = task_object(long);
        let awaited = resume_target(&value, scheduler.identity(), 0, Span::default()).unwrap();
        let captures = [Some(SendValue::from_value(&value).unwrap()), None, None, None];
        let targets = [Some(awaited.clone()), None, None, None];
        let frame = scheduler.prepare_resume(project, 0, "worker".into(), captures, targets, waiter, cancel).unwrap();
        register_resume(awaited, waiter, frame);
        task_finish(owner);
        assert_eq!(probe_scope(owner), (1, true, false));
        assert_eq!(probe_resume(long), (1, false, false));
        assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 2);

        let earlier = scheduler.schedule_deadline(None, Instant::now(), None);
        let limit = Instant::now() + TIMEOUT;
        while !probe_scope(earlier).2 {
            assert!(Instant::now() < limit, "earlier deadline did not preempt the far-future head");
            std::thread::yield_now();
        }
        assert_eq!(probe_resume(earlier), (0, false, false));
        let due = Instant::now() + Duration::from_millis(40);
        let later = scheduler.schedule_deadline(None, due, None);
        while !probe_scope(later).2 {
            assert!(Instant::now() < limit, "a short positive timer never matured");
            std::thread::yield_now();
        }
        assert!(Instant::now() >= due);
        assert_eq!(probe_resume(later), (0, false, false));
        assert!(!probe_scope(long).2, "short timer drained an unrelated deadline");
        assert!(cancel_resume_probe(owner));
        let limit = Instant::now() + TIMEOUT;
        while !probe_scope(waiter).2 {
            assert!(Instant::now() < limit, "cancelled timer did not publish and wake the VM");
            std::thread::yield_now();
        }
        scheduler.wait();
        assert_eq!(probe_resume(long), (0, true, false));
        assert_eq!(probe_resume(owner), (0, true, false));
        assert_eq!(probe_resume(waiter), (0, false, false));
        assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
        assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn rejected_deadline_task_never_admits_timer_ticket_or_creates_reactor() {
        let scheduler = Scheduler::new(1, Arc::default());
        let parent = create_task_state(None, None, scheduler.identity()).0;
        let failed = scheduler.reject_deadline(Some(parent), crate::ir::DeadlineFailure::OutOfRange, None);
        assert!(scheduler.timers.get().is_none());
        assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 0);
        assert_eq!(probe_resume(failed), (0, false, true));
        assert_eq!(probe_scope(parent), (0, false, false));
        task_finish(parent);
        assert_eq!(probe_resume(parent), (0, false, true));
        scheduler.wait();
    }

    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn private_local_io_completes_and_cancels_real_held_tasks_without_a_worker_lease() {
        use crate::local_io::ReadCompletion;
        let scheduler = Scheduler::new(1, Arc::default());
        let owner = create_task_state(None, None, scheduler.identity()).0;
        let source = r#"
            async fn worker(target: Task, expected: bool) {
                let ready = await target.Join();
                if ready != expected { Panic("unexpected private I/O Task terminal"); }
            }
            fn declare(target: Task, expected: bool) {
                Task.LaunchResumable(worker, target, expected);
            }
            fn main() {}
        "#;
        // The checked slice permits plain Bool/Task captures, not an OS handle.
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (write, read) = mpsc::channel();
        let mut parked = Vec::new();
        for _ in 0..31 {
            parked.push(scheduler.private_local_read(Some(owner), write.clone()).unwrap());
        }
        let success = scheduler.private_local_read(None, write).unwrap();
        let (refused, refusal) = mpsc::channel();
        assert_eq!(scheduler.private_local_read(Some(owner), refused), Err(56));
        assert!(matches!(refusal.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
        assert_eq!(probe_scope(owner), (31, false, false));
        let wait_for = |target: i64, expected: bool| {
            let (id, cancel) = create_task_state(None, None, scheduler.identity());
            let object = task_object(target);
            let slot = resume_target(&object, scheduler.identity(), 0, Span::default()).unwrap();
            let captures = [Some(SendValue::from_value(&object).unwrap()),
                Some(SendValue::from_value(&crate::Value::Bool(expected)).unwrap()), None, None];
            let targets = [Some(slot.clone()), None, None, None];
            let frame = scheduler.prepare_resume(project.clone(), 0, "worker".into(),
                captures, targets, id, cancel).unwrap();
            register_resume(slot, id, frame);
            id
        };
        let succeeded = wait_for(success.0, true);
        let cancelled = wait_for(parked[0].0, false);
        let service = scheduler.private_local_io_service();
        let before_submission_timeout = Instant::now() + TIMEOUT;
        while !parked.iter().chain(std::iter::once(&success))
            .all(|(_, key)| service.test_kernel_read_pending(*key))
        {
            assert!(Instant::now() < before_submission_timeout, "read never reached the kernel");
            std::thread::yield_now();
        }
        assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 34);
        assert_eq!(probe_scope(owner), (31, false, false));
        assert_eq!(probe_resume(success.0).0, 1);
        assert_eq!(probe_resume(parked[0].0).0, 1);
        let (barrier, observed) = mpsc::channel();
        scheduler.enqueue(Work::Probe(Box::new(move || barrier.send(()).unwrap())));
        observed.recv_timeout(TIMEOUT).unwrap(); // the sole Wang worker was free
        assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);

        assert!(scheduler.private_local_io_service().offer(success.1, 73));
        assert!(!scheduler.private_local_io_service().offer(success.1, 74));
        assert_eq!(read.recv_timeout(TIMEOUT).unwrap(), (ReadCompletion::Byte(73), Some(73)));
        task_finish(owner);
        assert!(cancel_resume_probe(owner));
        for _ in 0..31 {
            assert_eq!(read.recv_timeout(TIMEOUT).unwrap(), (ReadCompletion::Aborted, None));
        }
        let until = Instant::now() + TIMEOUT;
        while scheduler.state.pending.load(Ordering::SeqCst) != 0 {
            assert!(Instant::now() < until, "local I/O Task drain failed");
            std::thread::yield_now();
        }
        scheduler.wait();
        assert_eq!(probe_resume(owner), (0, true, false));
        assert_eq!(probe_resume(succeeded), (0, false, false));
        assert_eq!(probe_resume(cancelled), (0, false, false));
        for (task, _) in parked { assert_eq!(probe_resume(task), (0, true, false)); }
        assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);

        // Restart the idle monitor and stop it after its real successful
        // packet but before Task publication. Cancellation still wins.
        let (write, read) = mpsc::channel();
        let (id, key) = scheduler.private_local_read(None, write).unwrap();
        let service = scheduler.private_local_io_service();
        let (arrived, allow) = service.test_hold_acknowledged();
        assert!(service.offer(key, 0));
        arrived.recv_timeout(TIMEOUT).unwrap();
        assert!(!probe_scope(id).2);
        assert!(cancel_resume_probe(id));
        allow.send(()).unwrap();
        assert_eq!(read.recv_timeout(TIMEOUT).unwrap(), (ReadCompletion::Byte(0), None));
        scheduler.wait();
        assert_eq!(probe_resume(id), (0, true, false));

        // An unsolicited real ERROR_OPERATION_ABORTED is I/O failure, not Task cancellation.
        let (write, read) = mpsc::channel();
        let (id, key) = scheduler.private_local_read(None, write).unwrap();
        let until = Instant::now() + TIMEOUT;
        while !service.test_kernel_read_pending(key) {
            assert!(Instant::now() < until, "unsolicited abort never reached the kernel");
            std::thread::yield_now();
        }
        assert!(service.test_abort_kernel_only(key));
        assert_eq!(read.recv_timeout(TIMEOUT).unwrap(), (ReadCompletion::Failed(995), None));
        scheduler.wait();
        assert_eq!(probe_resume(id), (0, false, true));

        // The earlier deadline must preempt another genuinely parked read.
        let (hold, held) = mpsc::channel();
        let (long, long_key) = scheduler.private_local_read(None, hold).unwrap();
        let before = service.receipts();
        let (write, read) = mpsc::channel();
        let (id, key) = scheduler.private_local_read_until(None, write, Duration::from_millis(100)).unwrap();
        assert_eq!(read.recv_timeout(TIMEOUT).unwrap(), (ReadCompletion::TimedOut, None));
        assert!(!service.offer(key, 0));
        assert_eq!(probe_resume(id), (0, false, true));
        assert_eq!(service.receipts().read, before.read + 1);
        assert_eq!(service.receipts().write, before.write);
        assert!(service.test_kernel_read_pending(long_key));
        assert!(cancel_resume_probe(long));
        assert_eq!(held.recv_timeout(TIMEOUT).unwrap(), (ReadCompletion::Aborted, None));
        scheduler.wait();

        // Lose the actual dequeue route with one kernel read and one kernel
        // write owned under the gate. Both MUST use independent event acks.
        let before = service.receipts();
        let (write, read) = mpsc::channel();
        let (id, key) = scheduler.private_local_read(None, write).unwrap();
        assert!(service.test_offer_then_lose_port(key, 91));
        assert_eq!(read.recv_timeout(TIMEOUT).unwrap(), (ReadCompletion::Unavailable, None));
        scheduler.wait();
        assert_eq!(probe_resume(id), (0, false, true));
        assert_eq!(service.receipts().read, before.read + 1);
        assert_eq!(service.receipts().write, before.write + 1);
        assert_eq!(service.receipts().recovered, before.recovered + 2);

        let (write, read) = mpsc::channel();
        let (id, key) = scheduler.private_local_read(None, write).unwrap();
        assert!(service.offer(key, 0));
        assert_eq!(read.recv_timeout(TIMEOUT).unwrap(), (ReadCompletion::Byte(0), Some(0)));
        scheduler.wait();
        assert_eq!(probe_resume(id), (0, false, false));
    }

    #[test]
    fn alternating_repeat_parks_on_only_one_target_under_inherited_cancel() {
        check_counted_selection("i % 2 == 0", [1, 2, 1, 2], 0xaa & 15, 0);
    }

    #[test]
    fn finite_repeat_schedule_authenticates_one_dormant_target_under_inherited_cancel() {
        check_counted_selection("!(i < 2) && i <= 3", [2, 2, 1, 1], 3, 3);
    }

    fn check_counted_selection(predicate: &str, selected: [usize; 4], mask: u8, descriptor: i64) {
        let scheduler = Scheduler::new(1, Arc::default());
        let project = build_sources(
            "main.wang",
            &[(
                "main.wang".into(),
                r#"
            async fn worker(first: Task, left: Task, right: Task, last: Task) {
                let start = await first.Join();
                for i in 0..4 {
                    let ready = await Task.Join(match (SCHEDULE_PREDICATE) {
                        true => left,
                        false => right,
                    });
                }
                let exit = await last.Join();
                Panic("cancelled alternating frame reached convergence");
            }
            fn declare(first: Task, left: Task, right: Task, last: Task) {
                Task.LaunchResumable(worker, first, left, right, last);
            }
            fn main() {}
        "#
                .replace("SCHEDULE_PREDICATE", predicate),
            )],
        )
        .unwrap();
        let plan = project.continuation("m0::worker").unwrap();
        assert_eq!(
            plan.sites.len(),
            3,
            "two handles must not duplicate the loop PC"
        );
        let repeat = &plan.sites[1];
        assert_eq!(repeat.alternate_task.unwrap().iterations, mask, "{plan:?}");
        assert_eq!(plan.packed_targets() >> 30, descriptor);
        assert_eq!(plan.select_task_slot(repeat.pc, -1), None);
        assert_eq!(plan.select_task_slot(repeat.pc, 4), None);
        for (i, expected) in selected.iter().enumerate() {
            assert_eq!(plan.select_task_slot(repeat.pc, 3 - i as i64), Some(*expected));
        }

        let task_ids: [i64; 4] =
            std::array::from_fn(|_| create_task_state(None, None, scheduler.identity()).0);
        let parent = create_task_state(None, None, scheduler.identity()).0;
        let (waiting, cancel) = create_task_state(None, Some(parent), scheduler.identity());
        task_finish(parent);
        let captures = task_ids.map(|id| Some(SendValue::from_value(&task_object(id)).unwrap()));
        let targets = task_ids.map(|id| {
            Some(resume_target(&task_object(id), scheduler.identity(), 0, Span::default()).unwrap())
        });
        let first = targets[0].as_ref().unwrap().clone();
        let frame = scheduler
            .prepare_resume(
                project,
                0,
                "worker".into(),
                captures,
                targets,
                waiting,
                cancel,
            )
            .unwrap();
        register_resume(first, waiting, frame);

        let snapshot = |terminal, active, inactive, ready_steps| {
            task_finish(terminal);
            // Each repeated ready epoch may queue the next Work behind the
            // barrier. Take one barrier for each such epoch, never a sleep.
            for _ in 0..ready_steps {
                let (sender, witness) = mpsc::channel();
                scheduler.enqueue(Work::Probe(Box::new(move || sender.send(()).unwrap())));
                witness.recv_timeout(TIMEOUT).unwrap();
            }
            assert_eq!(probe_resume(active).0, 1);
            assert_eq!(probe_resume(inactive).0, 0);
            assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
            assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 1);
            assert_eq!(probe_scope(parent), (1, true, false));
        };
        let first = selected[0];
        let other = 3 - first;
        let ready_steps = selected.into_iter().take_while(|slot| *slot == first).count();
        snapshot(task_ids[0], task_ids[first], task_ids[other], 1);
        snapshot(task_ids[first], task_ids[other], task_ids[first], ready_steps);
        assert!(cancel_resume_probe(parent));
        let deadline = Instant::now() + TIMEOUT;
        while scheduler.state.pending.load(Ordering::SeqCst) != 0 {
            assert!(
                Instant::now() < deadline,
                "alternating ticket failed to drain"
            );
            std::thread::yield_now();
        }
        assert_eq!(probe_resume(waiting), (0, true, false));
        assert_eq!(probe_resume(parent), (0, true, false));
        assert_eq!(probe_resume(task_ids[other]), (0, false, false));
        assert_eq!(probe_resume(task_ids[3]), (0, false, false));
        assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
        task_finish(task_ids[other]);
        task_finish(task_ids[3]);
    }

    #[test]
    fn nested_inner_arm_is_cancellable_with_one_worker_and_one_ticket() {
        for point in ["dormant", "after-arm", "complete"] {
            check_branch(true, point, BranchTest::Nested);
        }
    }

    #[test]
    fn finished_parent_body_waits_for_a_resumable_child_without_occupying_worker() {
        check_cancel_at(2, "complete", true);
    }

    #[test]
    fn one_worker_can_serve_independent_work_and_cancel_around_each_epoch() {
        for pc in 0..3 {
            for point in ["dormant", "ready", "after-delivery"] {
                check_cancel_at(pc, point, false);
                check_cancel_at(pc, point, true);
            }
        }
    }
}
