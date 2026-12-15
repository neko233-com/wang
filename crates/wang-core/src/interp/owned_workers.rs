use std::sync::mpsc;
use std::time::Duration;

use super::{OwnedWorkerShutdown, SendValue, Vm};
use crate::host::StdHost;
use crate::scheduler::{OwnedScheduler, SchedulerBinding};
use crate::{Span, Value};

const SOURCE: &str = include_str!("../../tests/fixtures/owned_worker_shutdown.wang.txt");

fn program() -> Vm<StdHost> {
    let checked = crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let mut vm = Vm::new(StdHost::with_args(Vec::new()));
    vm.load(checked, false).unwrap();
    vm
}

fn call(vm: &mut Vm<StdHost>, name: &str, args: Vec<Value>) -> Value {
    // Use the normal checked call to admit work without run_function's final
    // wait, so it is the explicit terminal operation that drains this graph.
    vm.call_function(0, name, args, Span::default()).unwrap()
}

fn owned_single_worker(vm: &mut Vm<StdHost>) -> std::sync::Arc<crate::scheduler::Scheduler> {
    assert!(vm.scheduler.is_none());
    let binding = SchedulerBinding::Owned(OwnedScheduler::new(1, vm.fs_grants.clone()));
    let queue = binding.queue().clone();
    vm.scheduler = Some(binding);
    queue
}

fn number(value: Value) -> i64 {
    let Value::Int(result) = value else { panic!("expected the checked integer signal") };
    result
}

#[test]
fn owned_workers_finish_drains_checked_descendants_and_joins_grown_workers() {
    let mut vm = program();
    let queue = owned_single_worker(&mut vm);
    // A live queue clone in another VM does not acquire the close authority.
    let mut attached = program();
    attached.attach_scheduler(queue.clone());
    assert_eq!(attached.finish_owned_workers(), None);

    let ready = call(&mut vm, "channel", Vec::new());
    let gate = call(&mut vm, "channel", Vec::new());
    let result = call(&mut vm, "channel", Vec::new());
    call(&mut vm, "begin", vec![ready.clone(), gate.clone(), result.clone()]);
    assert_eq!(number(call(&mut vm, "observe", vec![ready.clone()])), 1);

    let (start, release) = mpsc::sync_channel::<()>(1);
    let send_gate = SendValue::from_value(&gate).unwrap();
    let joined = std::thread::scope(|scope| {
        let driver = scope.spawn(move || {
            release.recv_timeout(Duration::from_secs(2)).unwrap();
            let mut control = program();
            let allowed = call(&mut control, "put", vec![send_gate.into_value(), Value::Int(1)]);
            assert!(matches!(allowed, Value::Bool(true)));
        });
        // The registered parent was waiting on its own gate. Its linked child
        // has not been created at this point. The parent owns the only worker
        // initially; a real join must grow the pool for the new child.
        start.send(()).unwrap();
        let reaped = vm.finish_owned_workers().unwrap();
        driver.join().unwrap();
        reaped
    });
    assert_eq!(joined, OwnedWorkerShutdown { joined: 2, panicked: 0 });

    let mut control = program();
    assert_eq!(number(call(&mut control, "observe", vec![result.clone()])), 42);
    for ch in [ready, gate, result] { call(&mut control, "close", vec![ch]); }
    // The shared queue Arc was deliberately kept live through the close/join.
    drop(queue);
}

#[test]
fn owned_workers_finish_waits_for_the_real_deadline_service_before_joining() {
    let mut vm = program();
    let result = call(&mut vm, "channel", Vec::new());
    owned_single_worker(&mut vm);
    call(&mut vm, "begin_timed", vec![result.clone()]);
    let joined = vm.finish_owned_workers().unwrap();
    assert!(joined.joined >= 1 && joined.joined <= 2);
    assert_eq!(joined.panicked, 0);

    let mut control = program();
    assert_eq!(number(call(&mut control, "observe", vec![result.clone()])), 83);
    call(&mut control, "close", vec![result]);
}

#[test]
fn owned_workers_finish_on_vm_without_admissions_does_not_create_a_pool() {
    let mut vm = program();
    let result = call(&mut vm, "channel", Vec::new());
    call(&mut vm, "close", vec![result]);
    assert!(vm.scheduler.is_none());
    assert_eq!(vm.finish_owned_workers(), Some(OwnedWorkerShutdown::default()));
}