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
        self.gate = handle_id(&args[0], "Channel").unwrap();
        self.task = handle_id(&args[1], "Task").unwrap();
        if name == "recorded" {
            return Ok(Value::Void);
        }
        assert_eq!(name, "observed");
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

#[test]
fn named_host_fault_drains_receive_and_full_send_then_joins_nonzero_success() {
    for (setup, wait, expected) in [
        ("", "gate.Receive();", None),
        ("gate.Send(11);", "gate.Send(22);", Some(11)),
    ] {
        let source = format!(
            r#"
            extern fn observed(gate: Channel<int>, job: Task);
            fn block(gate: Channel<int>) {{ {wait} }}
            fn read(gate: Channel<int>) {{ gate.Receive(); }}
            fn service() {{
                let gate: Channel<int> = Channel.Create(1);
                {setup}
                let job = Task.Launch(block, gate);
                observed(gate, job);
                Panic("host call failed");
                Io.Println("unreachable");
            }}
            fn finite() -> int {{
                let gate: Channel<int> = Channel.Create(1);
                let job = Task.Launch(read, gate);
                observed(gate, job);
                gate.Send(7);
                return 9;
            }}
            fn main() {{}}
        "#
        );
        let (mut vm, scheduler) = fixture(&source, 1);
        let errors = vm.run_function(0, "service", vec![]).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].message, "runtime error: host call failed");
        assert_eq!(
            errors[0].span.unwrap().start as usize,
            source.find("Panic(").unwrap()
        );
        assert_eq!(errors[0].file.as_ref().unwrap().text, source);
        let probe = vm.host();
        assert!(probe.output.is_empty());
        assert_eq!(outcome(probe.task), Some(TaskOutcome::Cancelled));
        assert_eq!(channel_is_closed(probe.gate), Some(false));
        assert_eq!(
            channel_try_recv_value(probe.gate).map(|value| {
                let SendValue::Int(n) = value else {
                    panic!("wrong channel message")
                };
                n
            }),
            expected
        );
        assert_eq!(channel_len(probe.gate), Some(0));
        assert!(scheduler.reusable_after_failure());
        for budget in [Some(Duration::ZERO), None] {
            vm.root_budget = budget;
            assert!(matches!(
                vm.run_function(0, "finite", vec![]).unwrap(),
                Value::Int(9)
            ));
            assert_eq!(outcome(vm.host().task), Some(TaskOutcome::Completed));
            assert!(scheduler.reusable_after_failure());
        }
    }
}

#[test]
fn named_host_keeps_foreign_handle_and_shared_token_out_of_its_owner() {
    let src = r#"
        extern fn observed(gate: Channel<int>, job: Task);
        fn block(gate: Channel<int>) { gate.Receive(); }
        fn service(foreign: Task, token: CancellationToken) {
            Assert(!foreign.IsDone() && !token.IsCancelled());
            let gate: Channel<int> = Channel.Create(1);
            let job = Task.LaunchWith(token, block, gate);
            observed(gate, job);
            Panic("only my work");
        }
        fn alive() -> int { return 42; }
        fn main() {}
    "#;
    let (mut vm, scheduler) = fixture(src, 2);
    let program = vm.project().unwrap().clone();
    let channel = channel_create(1);
    let gate = handle_id(&channel, "Channel").unwrap();
    let _rescue = Rescue::arm(gate);
    let other = Arc::new(RootInvocation::default());
    let admission = other.reserve().unwrap();
    let token = new_token();
    let shared = token_flag_value(&token).unwrap();
    let (id, flag) = create_task_state(Some(shared.clone()), None, scheduler.identity());
    scheduler.submit_task(
        program.clone(),
        0,
        "block".into(),
        vec![SendValue::from_value(&channel).unwrap()],
        id,
        flag.clone(),
        false,
        None,
        Some(admission),
    );
    let slot = channel_slot(gate).unwrap();
    until(|| slot.observed_wait.load(Ordering::SeqCst));
    drop(slot.state.lock().unwrap());
    let errors = vm
        .run_function(0, "service", vec![task_object(id), token])
        .unwrap_err();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert_eq!(errors[0].message, "runtime error: only my work");
    assert!(errors[1].message.contains("reuse refused"));
    let job = vm.host().task;
    assert_eq!(outcome(job), Some(TaskOutcome::Cancelled));
    assert!(Arc::ptr_eq(
        task_record(job).unwrap().cancel.token.as_ref().unwrap(),
        &shared
    ));
    assert!(!shared.load(Ordering::SeqCst));
    assert!(!flag.is_cancelled());
    assert_eq!(outcome(id), None);
    assert!(vm.run().unwrap_err()[0].message.contains("reuse refused"));
    assert!(vm.load(program, false).unwrap_err()[0]
        .message
        .contains("reuse refused"));
    assert!(vm.run_function(0, "alive", vec![]).unwrap_err()[0]
        .message
        .contains("reuse refused"));
    release(&mut vm, gate);
    until(|| scheduler.reusable_after_failure());
    assert_eq!(outcome(id), Some(TaskOutcome::Completed));
    assert!(other.close_and_wait(Instant::now() + LIMIT, Some(&scheduler)));
    assert!(matches!(
        vm.run_function(0, "alive", vec![]).unwrap(),
        Value::Int(42)
    ));
}

#[test]
fn same_vm_request_quiesces_before_500_and_restores_the_live_outer_owner() {
    let src = r#"
        extern fn observed(gate: Channel<int>, job: Task);
        fn block(gate: Channel<int>) { gate.Receive(); }
        fn launch(gate: Channel<int>) -> Task { return Task.Launch(block, gate); }
        fn bad(request: string) -> string {
            let gate: Channel<int> = Channel.Create(1);
            let job = Task.Launch(block, gate);
            observed(gate, job);
            Panic("request failure");
            return request;
        }
        fn mark(gate: Channel<int>) { gate.Send(9); }
        fn spawn(gate: Channel<int>) {
            gate.Receive();
            let child = Task.Launch(mark, gate);
        }
        fn good(request: string) -> string {
            let gate: Channel<int> = Channel.Create(1);
            let job = Task.Launch(spawn, gate);
            observed(gate, job);
            gate.Send(7);
            return request;
        }
        fn fail_outer() { Panic("outer failure"); }
        fn alive() -> int { return 23; }
        fn main() {}
    "#;
    let (mut vm, scheduler) = fixture(src, 3);
    let channel = channel_create(1);
    let gate = handle_id(&channel, "Channel").unwrap();
    let _rescue = Rescue::arm(gate);
    let mut outer = 0;
    let errors = vm.probe_host_scope(|vm| {
        let handle = vm.run_function(0, "launch", vec![channel]).unwrap();
        outer = handle_id(&handle, "Task").unwrap();
        let slot = channel_slot(gate).unwrap();
        until(|| slot.observed_wait.load(Ordering::SeqCst));
        drop(slot.state.lock().unwrap());
        // The same dispatcher as Http.Serve, without binding a socket.
        let reply = http_response(vm,0,Span::default(),"bad","bad".into()).unwrap();
        assert_eq!(reply,"HTTP/1.1 500 Internal Server Error\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nruntime error: request failure");
        assert_eq!(outcome(vm.host().task), Some(TaskOutcome::Cancelled));
        assert_eq!(channel_is_closed(vm.host().gate), Some(false));
        assert!(!vm.in_http_request());
        assert_eq!(outcome(outer), None);
        assert!(!task_is_cancelled(outer));
        // No Join in the successful handler: both the worker and its late,
        // unstructured child must finish without waiting on the server.
        let reply = http_response(vm,0,Span::default(),"good","yes".into()).unwrap();
        assert_eq!(reply,"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 3\r\n\r\nyes");
        assert_eq!(outcome(vm.host().task),Some(TaskOutcome::Completed));
        assert!(matches!(channel_try_recv_value(vm.host().gate), Some(SendValue::Int(9))));
        assert!(!vm.in_http_request());
        assert_eq!(outcome(outer),None);
        assert!(!task_is_cancelled(outer));
        vm.run_function(0,"fail_outer",vec![])
    }).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, "runtime error: outer failure");
    assert_eq!(outcome(outer), Some(TaskOutcome::Cancelled));
    assert!(scheduler.reusable_after_failure());
    assert!(matches!(
        vm.run_function(0, "alive", vec![]).unwrap(),
        Value::Int(23)
    ));
}

#[test]
fn request_timeout_stops_dispatch_and_preserves_both_retirement_barriers() {
    let src = r#"
        extern fn recorded(gate: Channel<int>, job: Task);
        fn block(gate: Channel<int>) { gate.Receive(); }
        fn mark(gate: Channel<int>) { gate.Send(77); }
        fn launch(gate: Channel<int>) -> Task { return Task.Launch(mark, gate); }
        fn slow(request: string) -> string {
            let gate: Channel<int> = Channel.Create(1);
            let job = Task.Launch(mark, gate);
            recorded(gate, job);
            Panic("preserve request location");
            return request;
        }
        fn good(request: string) -> string { return request; }
        fn alive() -> int { return 42; }
        fn main() {}
    "#;
    let (mut vm, scheduler) = fixture(src, 1);
    vm.root_budget = Some(Duration::ZERO);
    let program = vm.project().unwrap().clone();
    let block = || {
        let gate = channel_create(1);
        let key = handle_id(&gate, "Channel").unwrap();
        let (id, flag) = create_task_state(None, None, scheduler.identity());
        scheduler.submit_task(
            program.clone(),
            0,
            "block".into(),
            vec![SendValue::from_value(&gate).unwrap()],
            id,
            flag,
            false,
            None,
            None,
        );
        (key, id)
    };
    let (a, first) = block();
    let _release_a = Rescue::arm(a);
    let slot = channel_slot(a).unwrap();
    until(|| slot.observed_wait.load(Ordering::SeqCst));
    drop(slot.state.lock().unwrap());
    // FIFO: external A (blocked), outer worker, external B, request worker.
    // The two external gates let us retire the owners independently.
    let outer_gate = channel_create(1);
    let outer_key = handle_id(&outer_gate, "Channel").unwrap();
    let (mut outer, mut b, mut second) = (0, 0, 0);
    let errors = vm
        .probe_host_scope(|vm| {
            let handle = vm.run_function(0, "launch", vec![outer_gate]).unwrap();
            outer = handle_id(&handle, "Task").unwrap();
            (b, second) = block();
            let stop = http_response(vm, 0, Span::default(), "slow", "bad".into()).unwrap_err();
            assert!(stop.message.contains("server stopped"));
            assert!(!vm.in_http_request());
            assert!(!task_is_cancelled(outer));
            assert!(task_is_cancelled(vm.host().task));
            // No second handler, even if the caller tries to ignore Stop.
            assert!(http_response(vm, 0, Span::default(), "good", "must-not-run".into()).is_err());
            assert!(vm.run_function(0, "alive", vec![]).unwrap_err()[0]
                .message
                .contains("reuse refused"));
            Err::<(), _>(vec![stop.diagnostic(&program)])
        })
        .unwrap_err();
    let _release_b = Rescue::arm(b);
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "runtime error: preserve request location"
    );
    assert_eq!(
        errors[0].span.unwrap().start as usize,
        src.find("Panic(").unwrap()
    );
    assert_eq!(errors[0].file.as_ref().unwrap().text, src);
    assert!(errors[0]
        .notes
        .iter()
        .any(|s| s.contains("in ") && s.contains("slow")));
    assert!(errors[1].message.contains("HTTP request cleanup timed out"));
    assert!(errors[2].message.contains("root cleanup timed out"));
    assert!(task_is_cancelled(outer));
    assert!(!task_is_cancelled(first));
    assert!(!task_is_cancelled(second));
    assert!(vm.run().unwrap_err()[0].message.contains("reuse refused"));
    assert!(vm.load(program.clone(), false).unwrap_err()[0]
        .message
        .contains("reuse refused"));
    release(&mut vm, a);
    let slot = channel_slot(b).unwrap();
    until(|| slot.observed_wait.load(Ordering::SeqCst));
    drop(slot.state.lock().unwrap());
    assert_eq!(outcome(first), Some(TaskOutcome::Completed));
    assert_eq!(outcome(outer), Some(TaskOutcome::Cancelled));
    assert_eq!(outcome(vm.host().task), None);
    assert!(vm.run_function(0, "alive", vec![]).unwrap_err()[0]
        .message
        .contains("reuse refused"));
    release(&mut vm, b);
    until(|| scheduler.reusable_after_failure());
    until(|| match vm.run_function(0, "alive", vec![]) {
        Ok(Value::Int(42)) => true,
        Err(e) if e[0].message.contains("reuse refused") => false,
        other => panic!("unexpected recovery: {other:?}"),
    });
    assert_eq!(outcome(second), Some(TaskOutcome::Completed));
    assert_eq!(outcome(vm.host().task), Some(TaskOutcome::Cancelled));
    assert_eq!(channel_len(outer_key), Some(0));
    assert_eq!(channel_len(vm.host().gate), Some(0));
}

#[test]
fn isolated_request_rejects_detach_before_evaluating_arguments() {
    let src = r#"
        fn detached(n: int) {}
        fn arg() -> int { Panic("evaluated argument"); return 0; }
        fn handler(request: string) -> string {
            wang func detached(arg());
            return request;
        }
        fn echo(request: string) -> string { return request; }
        fn main() {}
    "#;
    let (mut vm, scheduler) = fixture(src, 1);
    vm.probe_host_scope(|vm| {
        let response = http_response(vm,0,Span::default(),"handler","bad".into()).unwrap();
        assert_eq!(response,"HTTP/1.1 500 Internal Server Error\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nruntime error: detached work is unsupported in an isolated HTTP request");
        assert!(scheduler.reusable_after_failure());
        assert!(!vm.in_http_request());
        let raw = "HTTP/1.1 204 No Content\r\n\r\n";
        assert_eq!(http_response(vm,0,Span::default(),"echo",raw.into()).unwrap(),raw);
        Ok(())
    }).unwrap();
}

#[test]
fn timed_out_host_does_not_consume_reload_or_cancel_detached_work() {
    let src = r#"
        extern fn observed(gate: Channel<int>, job: Task);
        fn detached(gate: Channel<int>) { gate.Receive(); }
        fn queued(gate: Channel<int>) { gate.Send(77); }
        fn service() {
            let gate: Channel<int> = Channel.Create(1);
            wang func detached(gate);
            let job = Task.Launch(queued, gate);
            observed(gate, job);
            Panic("timed host");
        }
        fn alive() -> int { return 8; }
        fn main() -> int { Io.Println("old"); return 3; }
    "#;
    let (mut vm, scheduler) = fixture(src, 1);
    vm.root_budget = Some(Duration::ZERO);
    let pending = vm.reload_slot();
    let new = r#"fn main() -> int { Io.Println("new"); return 19; }"#;
    Vm::<Probe>::publish_reload(
        &pending,
        build_sources("root.wang", &[("root.wang".into(), new.into())]).unwrap(),
    );
    let errors = vm.run_function(0, "service", vec![]).unwrap_err();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert_eq!(errors[0].message, "runtime error: timed host");
    assert!(errors[1].message.contains("cleanup timed out"));
    let (gate, job) = (vm.host().gate, vm.host().task);
    assert!(task_is_cancelled(job));
    assert_eq!(outcome(job), None);
    assert!(vm.run().unwrap_err()[0].message.contains("reuse refused"));
    assert_eq!(vm.reload_count, 0);
    assert!(pending.lock().unwrap().is_some());
    release(&mut vm, gate);
    until(|| scheduler.reusable_after_failure());
    until(|| match vm.run_function(0, "alive", vec![]) {
        Ok(Value::Int(8)) => true,
        Err(errors) if errors[0].message.contains("reuse refused") => false,
        result => panic!("unexpected late recovery: {result:?}"),
    });
    assert_eq!(channel_len(gate), Some(0));
    assert_eq!(outcome(job), Some(TaskOutcome::Cancelled));
    assert!(pending.lock().unwrap().is_some());
    assert_eq!(vm.run().unwrap(), 19);
    assert_eq!(vm.reload_count, 1);
    assert!(pending.lock().unwrap().is_none());
    assert_eq!(vm.host().output, "new\n");
}
