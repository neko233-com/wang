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
    tx: mpsc::Sender<Job>,
    rx: Arc<Mutex<mpsc::Receiver<Job>>>,
    state: Arc<State>,
    parallelism: usize,
    workers: AtomicUsize,
    resumable: AtomicUsize,
    identity: u64,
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
    resume: Option<(crate::ast::ExprId, bool)>,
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
    await_id: crate::ast::ExprId,
    id: i64,
    cancel: Arc<crate::builtins::TaskCancellation>,
    ticket: FinishGuard,
}

#[cfg(not(target_arch = "wasm32"))]
impl ResumeJob {
    pub(crate) fn ready(self, value: bool) {
        let scheduler = self.ticket.0.clone();
        scheduler.enqueue(Job {
            scheduler: scheduler.clone(), program: self.program, module: self.module,
            name: self.name, args: self.captures.into_iter().flatten().collect(),
            cancel: Some(self.cancel), task_id: Some(self.id), fallible: true,
            resume: Some((self.await_id, value)), ticket: self.ticket,
        });
    }

    pub(crate) fn discard(self) {
        drop(self.captures);
        let mut ticket = self.ticket;
        ticket.release_slot();
        crate::builtins::task_finish(self.id);
        drop(ticket);
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Scheduler {
    pub(crate) fn new(parallelism: usize, fs_grants: Arc<crate::builtins::FsGrants>) -> Arc<Self> {
        let parallelism = parallelism.max(1);
        let (tx, rx) = mpsc::channel::<Job>();
        let state = Arc::new(State {
            pending: AtomicUsize::new(0),
            lock: Mutex::new(()),
            done: Condvar::new(),
        });
        let rx = Arc::new(Mutex::new(rx));
        let mut workers = 0;
        for _ in 0..parallelism {
            if spawn_worker(rx.clone(), state.clone(), workers) { workers += 1; }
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

    pub(crate) fn identity(&self) -> u64 { self.identity }

    pub(crate) fn prepare_resume(
        self: &Arc<Self>, program: Arc<CheckedProject>, module: usize, name: String,
        captures: [Option<SendValue>; crate::ir::RESUME_SLOTS], await_id: crate::ast::ExprId,
        id: i64, cancel: Arc<crate::builtins::TaskCancellation>,
    ) -> Option<ResumeJob> {
        self.resumable.try_update(Ordering::SeqCst, Ordering::SeqCst, |count| {
            (count < crate::ir::MAX_RESUMABLE_TASKS).then_some(count + 1)
        }).ok()?;
        self.state.pending.fetch_add(1, Ordering::SeqCst);
        Some(ResumeJob { captures, program, module, name, await_id, id, cancel, ticket: FinishGuard(self.clone(), true) })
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
        self.submit_job(program, module, name, args, Some(cancel), Some(task_id), fallible);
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
            resume: None,
            ticket: FinishGuard(self.clone(), false),
        };
        self.enqueue(job);
    }

    fn enqueue(&self, job: Job) {
        let rejected = if self.workers.load(Ordering::SeqCst) == 0 {
            Some(job)
        } else {
            self.tx.send(job).err().map(|failure| failure.0)
        };
        if let Some(Job { args, task_id, mut ticket, .. }) = rejected {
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
        if std::mem::take(&mut self.1) { self.0.resumable.fetch_sub(1, Ordering::SeqCst); }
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
fn spawn_worker(rx: Arc<Mutex<mpsc::Receiver<Job>>>, state: Arc<State>, index: usize) -> bool {
    std::thread::Builder::new()
        .name(format!("wang-worker-{index}"))
        .spawn(move || {
            crate::builtins::set_worker_thread_id(index as i64 + 2);
            worker_loop(rx, state, index)
        })
        .is_ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn worker_loop(
    rx: Arc<Mutex<mpsc::Receiver<Job>>>,
    _state: Arc<State>,
    index: usize,
) {
    loop {
        let job = {
            let receiver = rx.lock().expect("scheduler receiver poisoned");
            match receiver.recv() {
                Ok(job) => job,
                Err(_) => return,
            }
        };
        let mut guard = job.ticket;
        let task_id = job.task_id;
        let resumable = job.resume.is_some();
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
            let cancelled = || {
                cancel
                    .as_ref()
                    .is_some_and(|flag| flag.is_cancelled())
            };
            if resumable && cancelled() { return; }
            if resumable {
                vm.load_resume_project(job.program);
            } else if let Err(diagnostics) = vm.load(job.program, false) {
                if !cancelled() {
                    for diagnostic in diagnostics {
                        eprintln!("[wang] coroutine load error: {}", diagnostic.message);
                    }
                }
                return;
            }
            vm.set_fallible_task(job.fallible);
            vm.inject_ready_await(job.resume);
            let args = job.args.into_iter().map(SendValue::into_value).collect();
            if let Err(diagnostics) = vm.run_function(job.module, &job.name, args) {
                if !cancelled() {
                    if resumable {
                        crate::builtins::task_mark_failed(task_id.expect("resumable job id"));
                    }
                    for diagnostic in diagnostics {
                        if diagnostic.code.as_deref() == Some("E_TASK_PANIC") { continue; }
                        eprintln!(
                            "[wang] coroutine `{}` failed: {}",
                            job.name, diagnostic.message
                        );
                    }
                }
            }
        }));
        if result.is_err() {
            if resumable {
                crate::builtins::task_mark_failed(task_id.expect("resumable job id"));
            }
            eprintln!("[wang] a coroutine panicked");
        }
        guard.release_slot();
    }
}
