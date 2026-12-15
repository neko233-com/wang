use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{call, finish, index, install_single_worker, loaded};
use crate::builtins::{create_task_state, probe_resume, probe_scope, task_finish, task_object};
use crate::scheduler::ordinary_ownership::{Event, Ledger, Origin, Route};
use crate::value::Shared;
use crate::Value;

const WAIT: Duration = Duration::from_secs(5);

const REPEAT: &str = r#"
async fn worker(first: Task, left: Task, right: Task, last: Task) {
    let started = await first.Join();
    for i in 0..4 {
        let ready = await Task.Join(match (i % 2 == 0) {
            true => left,
            false => right,
        });
    }
    let exit = await last.Join();
}
fn declare(first: Task, left: Task, right: Task, last: Task) {
    Task.LaunchResumable(worker, first, left, right, last);
}
fn main() {}
"#;

const LOCAL_DEADLINE: &str = r#"
async fn worker(ms: int32, output: Channel<int64>, owner: Arc<int64>) {
    let d = Task.AfterMs(ms);
    let ready = await d.Join();
    if (ready) { output.TrySend(owner.Get()); }
}
fn declare(ms: int32, output: Channel<int64>, owner: Arc<int64>) {
    Task.LaunchResumable(worker, ms, output, owner);
}
fn output() -> Channel<int64> {
    return Channel.Create(1);
}
fn read(output: Channel<int64>) -> int64 {
    return output.ReceiveOr(0);
}
fn hold_later() -> Task {
    let ms: int32 = 60000;
    return Task.AfterMs(ms);
}
fn done(task: Task) -> bool {
    return task.IsDone();
}
fn cancel_held(task: Task) -> bool {
    return task.Cancel();
}
fn main() {}
"#;

fn until(message: &str, mut check: impl FnMut() -> bool) {
    let stop = Instant::now() + WAIT;
    while !check() {
        assert!(Instant::now() < stop, "{message}");
        std::thread::yield_now();
    }
}

fn frame(ledger: &Ledger) -> i64 {
    let (reserved, _, events) = ledger.snapshot();
    assert_eq!(reserved, 0);
    let ids = events.iter().filter_map(|event| match *event {
        Event::Bound(id, Origin::Entry, None, Route::Resumed) => Some(id),
        _ => None,
    }).collect::<Vec<_>>();
    let [frame] = ids.as_slice() else { panic!("expected one checked resumed frame: {events:?}") };
    index(&events, Event::FrameAdmitted(*frame));
    *frame
}

fn turns(ledger: &Ledger, id: i64) -> Vec<Option<usize>> {
    ledger.snapshot().2.iter().filter_map(|event| match *event {
        Event::FrameTurn(frame, turn) if frame == id => Some(turn),
        _ => None,
    }).collect()
}

#[test]
fn one_admitted_frame_survives_repeated_park_and_winning_handoff_tail() {
    let mut vm = loaded(REPEAT);
    install_single_worker(&mut vm);
    let same_scheduler = vm.scheduler.as_ref().unwrap().queue().identity();
    // The harness drives safe outcomes on existing Task slots. None of
    // them carries a root receipt or occupies the one worker.
    let deps: [i64; 4] = std::array::from_fn(|_| create_task_state(None, None, same_scheduler).0);
    let (ledger, owner) = Ledger::test_entry();
    vm.ordinary_owner = Some(owner);
    let observed = catch_unwind(AssertUnwindSafe(|| {
        call(&mut vm, "declare", deps.into_iter().map(task_object).collect());
        let id = frame(&ledger);
        assert_eq!(probe_resume(deps[0]).0, 1);
        task_finish(deps[0]);
        until("frame did not park on left", || probe_resume(deps[1]).0 == 1);
        assert_eq!(probe_resume(deps[2]).0, 0);
        task_finish(deps[1]);
        until("same frame did not park on right", || probe_resume(deps[2]).0 == 1);
        assert_eq!(probe_resume(deps[1]).0, 0);
        task_finish(deps[2]);
        until("same frame did not repark at the final wait", || probe_resume(deps[3]).0 == 1);
        assert_eq!(frame(&ledger), id);
        assert_eq!(ledger.snapshot().1, 1);
        assert_eq!(turns(&ledger, id), [Some(1), Some(2), Some(2), Some(2), Some(2)]);

        let fence = ledger.probe_next_handoff();
        std::thread::scope(|scope| {
            let last = deps[3];
            let publisher = scope.spawn(move || task_finish(last));
            let check = catch_unwind(AssertUnwindSafe(|| {
                assert_eq!(fence.waiting.recv_timeout(WAIT).unwrap(), id);
                until("frame did not finish while its winning callback returned", || {
                    let (_, _, events) = ledger.snapshot();
                    events.contains(&Event::BodyRetired(id))
                        && events.contains(&Event::Terminal(id, crate::builtins::TaskOutcome::Completed))
                });
                let (_, live, events) = ledger.snapshot();
                assert_eq!(live, 1, "the still-live callback tail must retain the row");
                assert!(!events.contains(&Event::Retired(id)));
                assert_eq!(probe_resume(last).0, 0);
            }));
            let _ = fence.release.send(());
            publisher.join().unwrap();
            check.unwrap_or_else(|failure| resume_unwind(failure));
        });
        id
    }));
    for target in deps {
        if !probe_scope(target).2 {
            task_finish(target);
        }
    }
    finish(vm);
    let id = observed.unwrap_or_else(|failure| resume_unwind(failure));
    // The fixture itself supplies real Completed results. No assertion or
    // panic call needs to be embedded in the closed resumable tail.
    for target in deps {
        assert_eq!(probe_scope(target), (0, true, true));
        assert_eq!(probe_resume(target), (0, false, false));
    }
    let (reserved, live, events) = ledger.snapshot();
    assert_eq!((reserved, live), (0, 0));
    assert_eq!(events.iter().filter(|e| matches!(e, Event::Bound(..))).count(), 1);
    assert_eq!(turns(&ledger, id), [Some(1), Some(2), Some(2), Some(2), Some(2), Some(3)]);
    let final_turn = index(&events, Event::FrameTurn(id, Some(3)));
    let complete = index(&events, Event::Terminal(id, crate::builtins::TaskOutcome::Completed));
    let retired = index(&events, Event::Retired(id));
    assert!(final_turn < complete && complete < retired);
    assert!(index(&events, Event::BodyRetired(id)) < retired);
}

#[test]
fn checked_pc0_creates_one_real_deadline_child_with_an_independent_tail() {
    let mut vm = loaded(LOCAL_DEADLINE);
    install_single_worker(&mut vm);
    let output = call(&mut vm, "output", Vec::new());
    let owner = Arc::new(Mutex::new(Shared::Int(17)));
    let mut foreign_vm = loaded(LOCAL_DEADLINE);
    foreign_vm.attach_scheduler(vm.scheduler.as_ref().unwrap().queue().clone());
    let foreign = call(&mut foreign_vm, "hold_later", Vec::new());
    assert_eq!(foreign_vm.finish_owned_workers(), None);
    let probe = vm.scheduler.as_ref().unwrap().queue().probe_deadline_retirement();
    let (ledger, entry) = Ledger::test_entry();
    vm.ordinary_owner = Some(entry);
    let mut control = loaded(LOCAL_DEADLINE);
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        call(&mut vm, "declare", vec![Value::Int(0), output.clone(), Value::Arc(owner.clone())]);
        assert_eq!(probe.terminal.recv_timeout(WAIT).unwrap(), 2);
        let id = frame(&ledger);
        let (_, _, events) = ledger.snapshot();
        let children = events.iter().filter_map(|event| match *event {
            Event::Bound(child, Origin::ResumeProducer(producer), Some(parent), Route::Deadline)
                if producer == id && parent == id => Some(child),
            _ => None,
        }).collect::<Vec<_>>();
        let [child] = children.as_slice() else { panic!("missing the real PC0 child: {events:?}") };
        let child = *child;
        assert!(events.contains(&Event::Terminal(child, crate::builtins::TaskOutcome::Completed)));
        assert!(probe_scope(child).2);
        until("armed timer did not deliver PC1", || ledger.snapshot().2.contains(&Event::Retired(id)));
        assert_eq!(turns(&ledger, id), [None, Some(1)]);
        assert!(matches!(call(&mut control, "read", vec![output.clone()]), Value::Int(17)));
        assert!(matches!(call(&mut control, "read", vec![output.clone()]), Value::Int(0)));
        let (_, live, events) = ledger.snapshot();
        assert_eq!(live, 1);
        assert!(!events.contains(&Event::Retired(child)));
        assert!(matches!(call(&mut control, "done", vec![foreign.clone()]), Value::Bool(false)));

        probe.release.send(()).unwrap();
        assert_eq!(probe.retired.recv_timeout(WAIT).unwrap(), 1);
        let (_, live, events) = ledger.snapshot();
        assert_eq!(live, 0);
        index(&events, Event::Retired(child));
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Bound(..))).count(), 2);
        assert!(matches!(call(&mut control, "done", vec![foreign.clone()]), Value::Bool(false)));
    }));
    drop(probe);
    let stopped = call(&mut control, "cancel_held", vec![foreign]);
    finish(vm);
    outcome.unwrap_or_else(|failure| resume_unwind(failure));
    assert!(matches!(stopped, Value::Bool(true)));
    assert_eq!(Arc::strong_count(&owner), 1, "the real resumed capture was released");
}
