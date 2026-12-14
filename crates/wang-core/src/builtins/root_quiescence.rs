//! Private native VM tests. The host holds the root until the worker has
//! actually reached the channel wait, not just a source-level "ready" call.
use super::*;
use crate::driver::build_sources;
use crate::scheduler::{RootInvocation, Scheduler};
use std::sync::mpsc;

const LIMIT: Duration = Duration::from_secs(8);

fn until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + LIMIT;
    while !condition() {
        assert!(Instant::now() < deadline, "test handshake timed out");
        std::thread::yield_now();
    }
}

// A second bound independent of the root cleanup deadline. On regression
// unblock only this test's gate and fail, never count the rescue as a pass.
struct Rescue(mpsc::Sender<()>, Option<std::thread::JoinHandle<bool>>);

impl Rescue {
    fn arm(id: i64) -> Self {
        let (tx, rx) = mpsc::channel();
        let handle = std::thread::spawn(move || {
            if rx.recv_timeout(LIMIT).is_ok() {
                return false;
            }
            channel_close(0, Span::default(), id).unwrap();
            true
        });
        Self(tx, Some(handle))
    }
}

impl Drop for Rescue {
    fn drop(&mut self) {
        let _ = self.0.send(());
        let fired = self.1.take().unwrap().join().unwrap();
        if !std::thread::panicking() {
            assert!(!fired, "test watchdog had to release the channel");
        }
    }
}

#[derive(Default)]
struct Probe {
    gate: i64,
    task: i64,
    rescue: Option<Rescue>,
    output: String,
}

impl Host for Probe {
    fn print(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn eprint(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn now_ms(&mut self) -> i64 {
        0
    }

    fn call_extern(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        assert_eq!(name, "observed");
        self.gate = handle_id(&args[0], "Channel").unwrap();
        self.task = handle_id(&args[1], "Task").unwrap();
        self.rescue = Some(Rescue::arm(self.gate));
        let slot = channel_slot(self.gate).unwrap();
        until(|| slot.observed_wait.load(Ordering::SeqCst));
        // The marker was written under this lock. Acquiring it proves the
        // worker has actually issued the wait and released the mutex.
        drop(slot.state.lock().unwrap());
        assert!(!task_is_done(self.task));
        Ok(Value::Void)
    }
}

fn fixture(source: &str, workers: usize) -> (Vm<Probe>, Arc<Scheduler>) {
    let project = build_sources("root.wang", &[("root.wang".into(), source.into())]).unwrap();
    let scheduler = Scheduler::new(workers, Arc::default());
    let mut vm = Vm::new(Probe::default());
    vm.attach_scheduler(scheduler.clone());
    vm.root_budget = Some(Duration::from_secs(3));
    vm.load(project, false).unwrap();
    (vm, scheduler)
}

fn outcome(id: i64) -> Option<TaskOutcome> {
    task_record(id).unwrap().state.lock().unwrap().terminal
}

fn release(vm: &mut Vm<Probe>, gate: i64) {
    assert!(channel_send_value(vm, 0, Span::default(), gate, Value::Int(7), false).unwrap());
}

#[test]
fn receive_and_full_send_preserve_primary_error_and_channel_state() {
    for (setup, wait, resume, expected) in [
        ("", "gate.Receive();", "gate.Send(9);", None),
        (
            "gate.Send(41);",
            "gate.Send(42);",
            "gate.Receive();",
            Some(41),
        ),
    ] {
        let source = format!(
            r#"
            extern fn observed(gate: Channel<int>, job: Task);
            fn block(gate: Channel<int>) {{ {wait} }}
            fn main() {{
                let gate: Channel<int> = Channel.Create(1);
                {setup}
                let job = Task.Launch(block, gate);
                observed(gate, job);
                Panic("primary root failure");
                {resume}
                Io.Println("unreachable");
            }}
        "#
        );
        let (mut vm, scheduler) = fixture(&source, 1);
        let errors = vm.run().unwrap_err();
        let probe = vm.host();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].message, "runtime error: primary root failure");
        assert_eq!(
            errors[0].span.unwrap().start as usize,
            source.find("Panic(").unwrap()
        );
        assert_eq!(errors[0].file.as_ref().unwrap().text, source);
        assert!(probe.output.is_empty());
        assert_eq!(outcome(probe.task), Some(TaskOutcome::Cancelled));
        assert!(scheduler.reusable_after_failure());
        assert_eq!(channel_is_closed(probe.gate), Some(false));
        let queued = channel_try_recv_value(probe.gate).map(|v| {
            let SendValue::Int(i) = v else {
                panic!("unexpected channel payload")
            };
            i
        });
        assert_eq!(queued, expected);
        assert_eq!(channel_len(probe.gate), Some(0));
    }
}

#[test]
fn unstructured_grandchild_inherits_but_an_independent_job_does_not() {
    let source = r#"
        extern fn observed(gate: Channel<int>, job: Task);
        fn block(gate: Channel<int>) { gate.Receive(); }
        fn spawn(gate: Channel<int>, result: Channel<Task>) {
            let token = Cancel.Token();
            let child = Task.LaunchWith(token, block, gate);
            result.Send(child);
        }
        fn main() {
            let gate: Channel<int> = Channel.Create(1);
            let result: Channel<Task> = Channel.Create(1);
            let first = Task.Launch(spawn, gate, result);
            let child = result.Receive();
            Assert(first.Join());
            observed(gate, child);
            Panic("grandchild");
            gate.Send(1);
        }
        fn alive() -> int { return 42; }
    "#;
    let (mut vm, scheduler) = fixture(source, 2);
    let external = channel_create(1);
    let gate = handle_id(&external, "Channel").unwrap();
    let _rescue = Rescue::arm(gate);
    let (id, flag) = create_task_state(None, None, scheduler.identity());
    scheduler.submit_task(
        vm.project().unwrap().clone(),
        0,
        "block".into(),
        vec![SendValue::from_value(&external).unwrap()],
        id,
        flag.clone(),
        false,
        None,
    );
    let slot = channel_slot(gate).unwrap();
    until(|| slot.observed_wait.load(Ordering::SeqCst));
    let errors = vm.run().unwrap_err();
    assert_eq!(errors[0].message, "runtime error: grandchild");
    let child = vm.host().task;
    assert_eq!(outcome(child), Some(TaskOutcome::Cancelled));
    let child_slot = task_record(child).unwrap();
    assert!(!child_slot
        .cancel
        .token
        .as_ref()
        .unwrap()
        .load(Ordering::SeqCst));
    assert!(!flag.is_cancelled());
    assert_eq!(outcome(id), None);
    assert!(!scheduler.reusable_after_failure());
    assert!(vm.run_function(0, "alive", vec![]).unwrap_err()[0]
        .message
        .contains("reuse refused"));
    release(&mut vm, gate);
    until(|| scheduler.reusable_after_failure());
    assert_eq!(outcome(id), Some(TaskOutcome::Completed));
    assert!(matches!(
        vm.run_function(0, "alive", vec![]).unwrap(),
        Value::Int(42)
    ));
}

#[test]
fn detached_blocker_survives_timeout_and_owner_reaps_queued_job() {
    let source = r#"
        extern fn observed(gate: Channel<int>, job: Task);
        fn detached(gate: Channel<int>) { gate.Receive(); }
        fn queued(gate: Channel<int>) { gate.Send(33); }
        fn main() {
            let gate: Channel<int> = Channel.Create(1);
            wang func detached(gate);
            let job = Task.Launch(queued, gate);
            observed(gate, job);
            Panic("timed root");
            gate.Send(1);
        }
        fn alive() -> int { return 8; }
    "#;
    let (mut vm, scheduler) = fixture(source, 1);
    // The sole worker is in the detached receive. Even a zero budget must
    // seal admission and request cancellation before returning the error.
    vm.root_budget = Some(Duration::ZERO);
    let errors = vm.run().unwrap_err();
    let gate = vm.host().gate;
    let job = vm.host().task;
    assert_eq!(errors[0].message, "runtime error: timed root");
    assert!(errors[1].message.contains("cleanup timed out"));
    assert!(task_is_cancelled(job));
    assert_eq!(outcome(job), None);
    assert!(!scheduler.reusable_after_failure());
    let program = vm.project().unwrap().clone();
    assert!(vm.load(program, false).unwrap_err()[0]
        .message
        .contains("reuse refused"));
    assert!(vm.run().unwrap_err()[0].message.contains("reuse refused"));
    assert!(vm.run_function(0, "alive", vec![]).unwrap_err()[0]
        .message
        .contains("reuse refused"));
    release(&mut vm, gate);
    until(|| scheduler.reusable_after_failure());
    assert_eq!(outcome(job), Some(TaskOutcome::Cancelled));
    assert_eq!(channel_len(gate), Some(0));
    // Retirement follows scheduler accounting; retry only the explicit
    // refusal, never let the cancelled body run to manufacture a signal.
    until(|| match vm.run_function(0, "alive", vec![]) {
        Ok(Value::Int(8)) => true,
        Err(errors) if errors[0].message.contains("reuse refused") => false,
        result => panic!("unexpected late recovery: {result:?}"),
    });
}

#[test]
fn finite_success_and_nonzero_return_still_join_before_exit() {
    let source = r#"
        extern fn observed(gate: Channel<int>, job: Task);
        fn worker(gate: Channel<int>) { gate.Receive(); }
        fn main() -> int {
            let gate: Channel<int> = Channel.Create(1);
            let job = Task.Launch(worker, gate);
            observed(gate, job);
            gate.Send(1);
            return 7;
        }
    "#;
    let (mut vm, scheduler) = fixture(source, 1);
    for budget in [None, Some(Duration::ZERO)] {
        vm.root_budget = budget;
        assert_eq!(vm.run().unwrap(), 7);
        assert!(scheduler.reusable_after_failure());
        assert_eq!(outcome(vm.host().task), Some(TaskOutcome::Completed));
    }
}

#[test]
fn close_racing_prepublication_reservation_rejects_late_work_without_leaking_owner() {
    let owner = Arc::new(RootInvocation::default());
    let weak = Arc::downgrade(&owner);
    let mut ticket = owner.reserve().unwrap();
    let rollback = owner.reserve().unwrap();
    let (id, cancel) = create_task_state(None, None, 0);
    std::thread::scope(|scope| {
        let closing = scope.spawn(|| owner.close_and_wait(Instant::now() + LIMIT, None));
        until(|| owner.reserve().is_none());
        assert!(!owner.is_quiet());
        drop(rollback);
        assert!(!owner.is_quiet());
        ticket.bind(&cancel);
        assert!(cancel.is_cancelled());
        task_finish(id);
        drop(ticket);
        assert!(closing.join().unwrap());
    });
    assert_eq!(outcome(id), Some(TaskOutcome::Cancelled));
    assert!(owner.is_quiet() && owner.reserve().is_none());
    drop(owner);
    assert!(weak.upgrade().is_none());
}
