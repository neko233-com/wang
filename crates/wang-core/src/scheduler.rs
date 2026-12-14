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
}

#[cfg(not(target_arch = "wasm32"))]
enum Work {
    Ordinary(Job),
    Resumed(Box<ResumeJob>, bool),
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

    ticket: FinishGuard,
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct ResumeJob {
    // Drop captures before publishing terminal outcome. The ticket remains
    // owned until even the terminal delivery (and its wakeups) has finished.
    captures: [Option<SendValue>; crate::ir::RESUME_SLOTS],
    program: Arc<CheckedProject>,
    module: usize,
    name: String,
    pc: crate::ir::ResumePc,
    next_target: Option<Arc<crate::builtins::TaskSlot>>,
    spills: [Option<SendValue>; crate::ir::RESUME_SPILLS],
    #[cfg(test)]
    before_rearm: Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>,
    id: i64,
    cancel: Arc<crate::builtins::TaskCancellation>,
    ticket: FinishGuard,
}

#[cfg(not(target_arch = "wasm32"))]
impl ResumeJob {
    pub(crate) fn ready(self, value: bool) {
        let scheduler = self.ticket.0.clone();
        scheduler.enqueue(Work::Resumed(Box::new(self), value));
    }

    pub(crate) fn discard(self, failed: bool) {
        drop(self.captures);
        drop(self.spills);
        let mut ticket = self.ticket;
        ticket.release_slot();
        if failed {
            crate::builtins::task_mark_failed(self.id);
        }
        crate::builtins::task_finish(self.id);
        drop(ticket);
    }

    fn execute(mut self, value: bool, index: usize) {
        use crate::ir::ResumePc;
        if self.cancel.is_cancelled() {
            self.discard(false);
            return;
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut vm = Vm::<StdHost>::new(StdHost::new());
            vm.attach_scheduler(self.ticket.0.clone());
            vm.mark_worker();
            vm.set_profiler_tag(format!("worker-{index}"));
            vm.enter_task(Some(self.id), self.cancel.clone());
            vm.set_fallible_task(true);
            vm.load_resume_project(self.program.clone());
            vm.run_resume_step(
                self.module,
                &self.name,
                self.pc,
                value,
                &self.captures,
                &mut self.spills,
            )
        }));
        match result {
            Ok(Ok(true)) => {
                #[cfg(test)]
                if let Some((arrived, release)) = self.before_rearm.take() {
                    arrived.send(()).expect("test observer alive");
                    release
                        .recv_timeout(std::time::Duration::from_secs(10))
                        .expect("release test probe");
                }
                self.pc = ResumePc::Second;
                let target = self.next_target.take().expect("checked second target");
                crate::builtins::register_resume(target, self.id, self);
            }
            Ok(Ok(false)) => self.discard(false),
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
        })
    }

    pub(crate) fn identity(&self) -> u64 {
        self.identity
    }

    pub(crate) fn prepare_resume(
        self: &Arc<Self>,
        program: Arc<CheckedProject>,
        module: usize,
        name: String,
        captures: [Option<SendValue>; crate::ir::RESUME_SLOTS],
        next_target: Option<Arc<crate::builtins::TaskSlot>>,
        id: i64,
        cancel: Arc<crate::builtins::TaskCancellation>,
    ) -> Option<ResumeJob> {
        self.resumable
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |count| {
                (count < crate::ir::MAX_RESUMABLE_TASKS).then_some(count + 1)
            })
            .ok()?;
        self.state.pending.fetch_add(1, Ordering::SeqCst);
        Some(ResumeJob {
            captures,
            program,
            module,
            name,
            pc: crate::ir::ResumePc::First,
            next_target,
            spills: std::array::from_fn(|_| None),
            id,
            cancel,
            ticket: FinishGuard(self.clone(), true),
            #[cfg(test)]
            before_rearm: None,
        })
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
        self.submit_job(program, module, name, args, None, None, false);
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
    ) {
        self.submit_job(
            program,
            module,
            name,
            args,
            Some(cancel),
            Some(task_id),
            fallible,
        );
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
    ) {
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

            ticket: FinishGuard(self.clone(), false),
        };
        self.enqueue(Work::Ordinary(job));
    }

    fn enqueue(&self, job: Work) {
        let rejected = if self.workers.load(Ordering::SeqCst) == 0 {
            Some(job)
        } else {
            self.tx.send(job).err().map(|failure| failure.0)
        };
        let Some(rejected) = rejected else {
            return;
        };
        match rejected {
            Work::Resumed(frame, _) => frame.discard(true),
            #[cfg(test)]
            Work::Probe(_) => panic!("probe needs a live scheduler"),
            Work::Ordinary(Job {
                args,
                task_id,
                mut ticket,
                ..
            }) => {
                drop(args);
                ticket.release_slot();
                if let Some(id) = task_id {
                    crate::builtins::task_mark_failed(id);
                    crate::builtins::task_finish(id);
                } else {
                    eprintln!("[wang] could not admit a coroutine");
                }
                drop(ticket);
            }
        }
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
        let _guard = job.ticket;
        let task_id = job.task_id;
        let _task_guard = TaskFinishGuard(task_id);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let mut vm = Vm::<StdHost>::new(StdHost::new());
            vm.attach_scheduler(job.scheduler.clone());
            vm.mark_worker();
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

            let args = job.args.into_iter().map(SendValue::into_value).collect();
            if let Err(diagnostics) = vm.run_function(job.module, &job.name, args) {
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
    use super::*;
    use crate::{
        builtins::{
            cancel_resume_probe, create_task_state, probe_resume, register_resume, resume_target,
            task_finish, task_object,
        },
        driver::build_sources,
        value::Shared,
        Span,
    };
    use std::time::{Duration, Instant};

    const TIMEOUT: Duration = Duration::from_secs(10);

    // External test driver controls both target completions. It never joins
    // through Wang, so this test cannot pass by starting a replacement worker.
    fn check_epoch_two(cancel_phase: &str) {
        let scheduler = Scheduler::new(1, Arc::default());
        let program = build_sources(
            "main.wang",
            &[(
                "main.wang".into(),
                r#"
            async fn worker(first: Task, second: Task, owner: Arc<int>) {
                let a = await first.Join();
                let retained = owner.Clone();
                let b = await second.Join();
                Panic("cancelled PC2 cannot execute");
            }
            fn declare(first: Task, second: Task, owner: Arc<int>) {
                Task.LaunchResumable(worker, first, second, owner);
            }
            fn main() {}
        "#
                .into(),
            )],
        )
        .unwrap();
        let (first, _) = create_task_state(None, None, scheduler.identity());
        let (second, _) = create_task_state(None, None, scheduler.identity());
        let (waiting, cancel) = create_task_state(None, None, scheduler.identity());
        let first_slot = resume_target(
            &task_object(first),
            scheduler.identity(),
            0,
            Span::default(),
        )
        .unwrap();
        let second_slot = resume_target(
            &task_object(second),
            scheduler.identity(),
            0,
            Span::default(),
        )
        .unwrap();
        let owner = Arc::new(Mutex::new(Shared::Int(11)));
        let captures = [
            Some(SendValue::from_value(&task_object(first)).unwrap()),
            Some(SendValue::from_value(&task_object(second)).unwrap()),
            Some(SendValue::Arc(owner.clone())),
            None,
        ];
        let mut frame = scheduler
            .prepare_resume(
                program,
                0,
                "worker".into(),
                captures,
                Some(second_slot),
                waiting,
                cancel,
            )
            .unwrap();
        let (arrived, arrive) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let gate = cancel_phase == "before-rearm";
        if gate {
            frame.before_rearm = Some((arrived.clone(), released));
        } else {
            // Queue this after phase one below. While this probe is running
            // epoch two must be registered and no continuation can execute.
            let scheduler = scheduler.clone();
            let start = arrive;
            register_resume(first_slot, waiting, frame);
            task_finish(first);
            scheduler.enqueue(Work::Probe(Box::new(move || {
                arrived.send(()).unwrap();
                released.recv_timeout(TIMEOUT).unwrap();
            })));
            start.recv_timeout(TIMEOUT).unwrap();
            assert_eq!(probe_resume(second).0, 1);
            assert_eq!(Arc::strong_count(&owner), 3);
            assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 1);
            assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 1);
            assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
            if cancel_phase == "ready" {
                task_finish(second);
            }
            assert!(cancel_resume_probe(waiting));
            release.send(()).unwrap();
            assert_closed(&scheduler, waiting, &owner);
            if cancel_phase == "dormant" {
                assert_eq!(probe_resume(second).0, 0);
                task_finish(second);
            }
            return;
        }
        register_resume(first_slot, waiting, frame);
        task_finish(first);
        arrive.recv_timeout(TIMEOUT).unwrap();
        assert_eq!(probe_resume(second).0, 0);
        assert_eq!(Arc::strong_count(&owner), 3);
        assert!(cancel_resume_probe(waiting));
        release.send(()).unwrap();
        assert_closed(&scheduler, waiting, &owner);
        assert_eq!(probe_resume(second).0, 0);
        task_finish(second);
    }

    fn assert_closed(scheduler: &Scheduler, waiting: i64, owner: &Arc<Mutex<Shared>>) {
        let deadline = Instant::now() + TIMEOUT;
        while scheduler.state.pending.load(Ordering::SeqCst) != 0 {
            assert!(Instant::now() < deadline, "pending ticket failed to drain");
            std::thread::yield_now();
        }
        assert_eq!(probe_resume(waiting), (0, true, false));
        assert_eq!(scheduler.workers.load(Ordering::SeqCst), 1);
        assert_eq!(scheduler.resumable.load(Ordering::SeqCst), 0);
        assert_eq!(Arc::strong_count(owner), 1);
    }

    #[test]
    fn one_worker_serves_independent_work_at_second_await_and_cancellation_has_one_owner() {
        for phase in ["before-rearm", "dormant", "ready"] {
            check_epoch_two(phase);
        }
    }
}
