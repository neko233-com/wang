//! Native M:N goroutine scheduler.
//!
//! `go` creates a logical task. A fixed pool of OS worker threads (sized to
//! the machine's available parallelism) pulls tasks from one FIFO queue. This
//! is deliberately not a 1:1 `std::thread::spawn` per goroutine: a program can
//! create many more goroutines than cores without creating one OS thread each.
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
    tx: mpsc::Sender<Job>,
    state: Arc<State>,
    parallelism: usize,
}

#[cfg(not(target_arch = "wasm32"))]
struct Job {
    scheduler: Arc<Scheduler>,
    program: Arc<CheckedProject>,
    module: usize,
    name: String,
    args: Vec<SendValue>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Scheduler {
    pub(crate) fn new(parallelism: usize) -> Arc<Self> {
        let parallelism = parallelism.max(1);
        let (tx, rx) = mpsc::channel::<Job>();
        let state = Arc::new(State {
            pending: AtomicUsize::new(0),
            lock: Mutex::new(()),
            done: Condvar::new(),
        });
        let rx = Arc::new(Mutex::new(rx));
        for index in 0..parallelism {
            let rx = rx.clone();
            let state = state.clone();
            let _ = std::thread::Builder::new()
                .name(format!("wang-worker-{index}"))
                .spawn(move || {
                    crate::builtins::set_worker_thread_id(index as i64 + 2);
                    worker_loop(rx, state)
                });
        }
        Arc::new(Self {
            tx,
            state,
            parallelism,
        })
    }

    pub(crate) fn parallelism(&self) -> usize {
        self.parallelism
    }

    pub(crate) fn submit(
        self: &Arc<Self>,
        program: Arc<CheckedProject>,
        module: usize,
        name: String,
        args: Vec<SendValue>,
    ) {
        self.state.pending.fetch_add(1, Ordering::SeqCst);
        let job = Job {
            scheduler: self.clone(),
            program,
            module,
            name,
            args,
        };
        if self.tx.send(job).is_err() {
            self.finish();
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
struct FinishGuard(Arc<Scheduler>);

#[cfg(not(target_arch = "wasm32"))]
impl Drop for FinishGuard {
    fn drop(&mut self) {
        self.0.finish();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn worker_loop(rx: Arc<Mutex<mpsc::Receiver<Job>>>, _state: Arc<State>) {
    loop {
        let job = {
            let receiver = rx.lock().expect("scheduler receiver poisoned");
            match receiver.recv() {
                Ok(job) => job,
                Err(_) => return,
            }
        };
        let _guard = FinishGuard(job.scheduler.clone());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut vm = Vm::<StdHost>::new(StdHost::new());
            vm.attach_scheduler(job.scheduler.clone());
            vm.mark_worker();
            if let Err(diagnostics) = vm.load(job.program, false) {
                for diagnostic in diagnostics {
                    eprintln!("[wang] goroutine load error: {}", diagnostic.message);
                }
                return;
            }
            let args = job
                .args
                .into_iter()
                .map(SendValue::into_value)
                .collect();
            if let Err(diagnostics) = vm.run_function(job.module, &job.name, args) {
                for diagnostic in diagnostics {
                    eprintln!(
                        "[wang] goroutine `{}` failed: {}",
                        job.name, diagnostic.message
                    );
                }
            }
        }));
        if result.is_err() {
            eprintln!("[wang] a goroutine panicked");
        }
    }
}
