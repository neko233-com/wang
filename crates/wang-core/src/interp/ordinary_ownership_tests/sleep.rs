use std::time::{Duration, Instant};

use super::{
    assert_completed, call, index, loaded, Event, Ledger, Origin, OwnedWorkerShutdown, Route, TaskOutcome,
};
use crate::host::Host;
use crate::interp::root_eligibility::{Declined, Eligibility};
use crate::scheduler::ordinary_ownership::DrainStatus;
use crate::scheduler::{OwnedScheduler, SchedulerBinding};
use crate::{CheckedProject, Span, Value, Vm};
use std::sync::Arc;

const WORKERS: &str = r#"
fn signal() -> Channel<int64> {
    let out: Channel<int64> = Channel.Create(4);
    return out;
}
fn pause(ms: int32) { Time.SleepMs(ms); }
fn sleep_then_send(ms: int32, out: Channel<int64>, marker: int64) {
    pause(ms);
    Assert(out.TrySend(marker));
}
fn fail_after_launch(out: Channel<int64>) {
    let long: int32 = 5000;
    Task.Launch(sleep_then_send, long, out, 10);
    Assert(false);
}
fn launch(ms: int32, out: Channel<int64>, marker: int64) -> Task {
    return Task.Launch(sleep_then_send, ms, out, marker);
}
fn completed(task: Task) -> bool { return task.IsCompleted(); }
fn check_markers(out: Channel<int64>) {
    AssertEq(out.Len(), 2);
    let a = out.Receive();
    let b = out.Receive();
    Assert((a == 20 && b == 30) || (a == 30 && b == 20));
    out.Close();
}
"#;

fn waited(ledger: &Ledger) -> i64 {
    let until = Instant::now() + Duration::from_secs(3);
    loop {
        let (_, _, events) = ledger.snapshot();
        if let Some(id) = events.iter().find_map(|event| match *event {
            Event::SleepWait(id) => Some(id),
            _ => None,
        }) {
            return id;
        }
        assert!(Instant::now() < until, "never observed a real host sleep slice");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn closed_sleep_retires_only_the_authenticated_worker_without_a_later_marker() {
    let mut vm = loaded(WORKERS);
    vm.scheduler = Some(SchedulerBinding::Owned(OwnedScheduler::new(3, vm.fs_grants.clone())));
    let shared = vm.scheduler.as_ref().unwrap().queue().clone();
    let out = call(&mut vm, "signal", vec![]);
    let (own_ledger, close, entry) = Ledger::test_scope();
    vm.ordinary_owner = Some(entry);

    let mut foreign = loaded(WORKERS);
    foreign.attach_scheduler(shared.clone());
    let (foreign_ledger, _foreign_close, foreign_entry) = Ledger::test_scope();
    foreign.ordinary_owner = Some(foreign_entry);
    let foreign_task = call(&mut foreign, "launch", vec![Value::Int(500), out.clone(), Value::Int(20)]);

    let mut legacy = loaded(WORKERS);
    legacy.attach_scheduler(shared);
    let unowned_task = call(&mut legacy, "launch", vec![Value::Int(500), out.clone(), Value::Int(30)]);

    let error = vm.call_function(0, "fail_after_launch", vec![out.clone()], Span::default()).unwrap_err();
    let original = error.diagnostic(vm.project().unwrap());
    assert_eq!(original.message, "runtime error: assertion failed");

    // Observe a completed host wait slice in each actual, independently owned
    // Job. No wait on a foreign task or synthetic terminal drives close.
    let owned_id = waited(&own_ledger);
    let foreign_id = waited(&foreign_ledger);
    assert_ne!(owned_id, foreign_id);
    let result = close.on_error(original.clone(), Duration::from_secs(1));
    assert_eq!(result.status, DrainStatus::Quiet);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].message, original.message);
    assert_eq!(result.diagnostics[0].span, original.span);

    let (reserved, live, events) = own_ledger.snapshot();
    assert_eq!((reserved, live), (0, 0));
    assert_eq!(index(&events, Event::Bound(owned_id, Origin::Entry, None, Route::Ordinary)), 0);
    let waited = index(&events, Event::SleepWait(owned_id));
    let finished = index(&events, Event::BodyRetired(owned_id));
    let terminal = index(&events, Event::Terminal(owned_id, TaskOutcome::Cancelled));
    assert!(waited < finished && waited < terminal);
    assert!(finished.max(terminal) < index(&events, Event::Retired(owned_id)));
    assert!(!events.iter().any(|event| matches!(*event, Event::Bound(id, ..) if id == foreign_id)));

    // Only this finite fixture pool is joined; observers are real Task values.
    // The unrelated ticket is still open and both unrelated jobs must complete.
    assert_eq!(vm.finish_owned_workers(), Some(OwnedWorkerShutdown { joined: 3, panicked: 0 }));
    let (reserved, live, foreign_events) = foreign_ledger.snapshot();
    assert_eq!((reserved, live), (0, 0));
    assert_completed(&foreign_events, foreign_id, Origin::Entry, None);
    for task in [foreign_task, unowned_task] {
        assert!(matches!(call(&mut legacy, "completed", vec![task]), Value::Bool(true)));
    }
    call(&mut legacy, "check_markers", vec![out]);
}

fn checked(text: &str) -> Arc<CheckedProject> {
    crate::driver::build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap()
}

#[derive(Default)]
struct TraceHost(Vec<u64>);

impl Host for TraceHost {
    fn print(&mut self, _: &str) {}
    fn eprint(&mut self, _: &str) {}
    fn now_ms(&mut self) -> i64 { 0 }
    fn sleep_ms(&mut self, ms: u64) { self.0.push(ms); }
}

#[test]
fn sleep_proof_requires_the_worker_role_and_exact_leaf_without_touching_custom_main() {
    let helper = "fn wait(ms: int32) { Time.SleepMs(ms); } fn worker() { wait(1); }";
    assert!(Eligibility::prove(&checked(&format!(
        "{helper} fn main() {{ let task = Task.Launch(worker); Assert(task.Join()); }}"
    ))).is_ok());
    for main in [
        "fn main() { let task = Task.Launch(worker); wait(1); Assert(task.Join()); }",
        "fn setup() -> int32 { wait(1); return 1; } let started = setup(); fn main() {}",
    ] {
        // This is valid checked source, not failed admission at the language boundary.
        assert_eq!(Eligibility::prove(&checked(&format!("{helper} {main}"))).err(), Some(Declined::Opaque));
    }
    let opaque = checked(r#"
        extern fn delay() -> int32;
        fn worker() { Time.SleepMs(delay()); }
        fn main() { Task.Launch(worker); }
    "#);
    assert_eq!(Eligibility::prove(&opaque).err(), Some(Declined::Opaque));

    let wide = "fn worker(ms: int64) { Time.SleepMs(ms); } fn main() {}";
    assert!(crate::driver::build_sources("main.wang", &[("main.wang".into(), wide.into())]).is_err());

    let own_main = checked(r#"
        fn main() { Time.SleepMs(-3); Time.SleepMs(0); Time.SleepMs(7); }
    "#);
    let mut vm = Vm::new(TraceHost::default());
    vm.load(own_main, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().0, vec![0, 0, 7]);
}
