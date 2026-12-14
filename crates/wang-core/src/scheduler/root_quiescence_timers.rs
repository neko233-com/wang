//! Windows direct-deadline admission and retirement. Tests use private
//! schedulers, actual timer tasks, and bounded synchronization points.
use super::*;
use crate::builtins::{probe_resume, probe_scope, probe_task_registry};
use crate::{driver::build_sources, Host, Value};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(5);

fn until(mut observed: impl FnMut() -> bool) {
    let end = Instant::now() + LIMIT;
    while !observed() {
        assert!(Instant::now() < end, "deadline handoff timed out");
        std::thread::yield_now();
    }
}

fn reserve(owner: &Arc<RootInvocation>) -> Option<Admission> {
    Some(owner.reserve().expect("open invocation"))
}

struct Probe {
    scheduler: Arc<Scheduler>,
    earlier: Option<Instant>,
    parent: i64,
    timer: i64,
}

impl Host for Probe {
    fn print(&mut self, text: &str) {
        panic!("unexpected output: {text}");
    }
    fn eprint(&mut self, text: &str) {
        panic!("unexpected error: {text}");
    }
    fn now_ms(&mut self) -> i64 {
        0
    }

    fn call_extern(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        assert_eq!(name, "observed");
        let task = |v| match SendValue::from_value(v).unwrap() {
            SendValue::Handle { name, id } if name == "Task" => id,
            _ => panic!("missing timer handle"),
        };
        self.parent = task(&args[0]);
        self.timer = task(&args[1]);
        let expected = 1 + usize::from(self.earlier.is_some());
        let service = self.scheduler.timers.get().unwrap();
        until(|| {
            let (active, sleeping) = service.probe();
            active == expected
                && sleeping.is_some()
                && (self.earlier.is_none() || sleeping == self.earlier)
                && self.scheduler.state.pending.load(Ordering::SeqCst) == expected
        });
        if self.parent != self.timer {
            // No worker ticket left. Only the timer can finish this scope.
            assert_eq!(probe_scope(self.parent), (1, true, false));
        }
        assert_eq!(probe_scope(self.timer), (0, false, false));
        Ok(Value::Void)
    }
}

fn fixture(main: &str, scheduler: &Arc<Scheduler>, earlier: Option<Instant>) -> Vm<Probe> {
    let src = format!(
        r#"
        extern fn observed(parent: Task, timer: Task);
        fn create(handoff: Channel<Task>) {{
            let timer = Task.AfterMs(60000);
            handoff.Send(timer);
        }}
        fn main() {{ {main} Panic("timer root failure"); }}
        fn alive() -> int {{ return 7; }}
    "#
    );
    let program = build_sources("timers.wang", &[("timers.wang".into(), src)]).unwrap();
    let mut vm = Vm::new(Probe {
        scheduler: scheduler.clone(),
        earlier,
        parent: 0,
        timer: 0,
    });
    vm.attach_scheduler(scheduler.clone());
    vm.root_budget = Some(Duration::from_secs(3));
    vm.load(program, false).unwrap();
    vm
}

#[test]
fn ordinary_worker_timer_keeps_root_admission_after_parent_body_returns() {
    let scheduler = Scheduler::new(1, Arc::default());
    let mut vm = fixture(
        r#"
        let handoff: Channel<Task> = Channel.Create(1);
        let parent = Task.Launch(create, handoff);
        let timer = handoff.Receive();
        observed(parent, timer);
    "#,
        &scheduler,
        None,
    );
    let errors = vm.run().unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, "runtime error: timer root failure");
    for id in [vm.host().parent, vm.host().timer] {
        assert_eq!(probe_scope(id), (0, true, true));
        assert_eq!(probe_resume(id), (0, true, false));
    }
    assert_eq!(probe_task_registry(scheduler.identity()), (0, 2, 0, 0));
    assert_eq!(scheduler.timers.get().unwrap().probe().0, 0);
    assert!(scheduler.reusable_after_failure());
    assert!(matches!(
        vm.run_function(0, "alive", vec![]).unwrap(),
        Value::Int(7)
    ));

    // An initialized but fully retired timer service must allow VM reuse.
    // Both default and trial success still drain normally.
    let src = "fn main() -> int { let timer = Task.AfterMs(0); return 9; }";
    let program = build_sources("reuse.wang", &[("reuse.wang".into(), src.into())]).unwrap();
    vm.load(program, false).unwrap();
    for budget in [None, Some(Duration::ZERO)] {
        vm.root_budget = budget;
        assert_eq!(vm.run().unwrap(), 9);
        assert_eq!(scheduler.timers.get().unwrap().probe(), (0, None));
        assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 0);
    }
    assert_eq!(probe_task_registry(scheduler.identity()), (0, 4, 0, 0));
}

#[test]
fn root_error_wakes_owned_tail_without_consuming_an_earlier_independent_timer() {
    let scheduler = Scheduler::new(1, Arc::default());
    let external = Arc::new(RootInvocation::default());
    let earlier = Instant::now() + Duration::from_secs(30);
    let other = scheduler.schedule_deadline(None, earlier, reserve(&external));
    let mut vm = fixture(
        "let timer = Task.AfterMs(60000); observed(timer, timer);",
        &scheduler,
        Some(earlier),
    );
    let errors = vm.run().unwrap_err();
    assert_eq!(errors[0].message, "runtime error: timer root failure");
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors[1].message.contains("reuse refused"));
    assert_eq!(probe_resume(vm.host().timer), (0, true, false));
    assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 1);
    until(|| scheduler.timers.get().unwrap().probe() == (1, Some(earlier)));
    assert_eq!(probe_scope(other), (0, false, false));
    assert!(vm.run_function(0, "alive", vec![]).unwrap_err()[0]
        .message
        .contains("reuse refused"));

    // Only the independent owner closes this remaining timer.
    assert!(external.close_and_wait(Instant::now() + LIMIT, Some(&scheduler)));
    assert_eq!(probe_resume(other), (0, true, false));
    assert!(scheduler.reusable_after_failure());
    assert!(matches!(
        vm.run_function(0, "alive", vec![]).unwrap(),
        Value::Int(7)
    ));
}

#[test]
fn terminal_publication_is_not_yet_service_or_invocation_retirement() {
    let scheduler = Scheduler::new(1, Arc::default());
    let owner = Arc::new(RootInvocation::default());
    let due = Instant::now() + Duration::from_secs(60);
    let timer = scheduler.schedule_deadline(None, due, reserve(&owner));
    let service = scheduler.timers.get().unwrap();
    until(|| service.probe() == (1, Some(due)));
    let (entered, resume) = service.pause_after_publish();
    assert!(!owner.close_and_wait(Instant::now(), Some(&scheduler)));
    entered.recv_timeout(LIMIT).unwrap();
    assert_eq!(probe_resume(timer), (0, true, false));
    assert_eq!(service.probe(), (1, None));
    assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 1);
    assert!(!scheduler.reusable_after_failure());
    assert!(!owner.is_quiet());
    resume.send(()).unwrap();
    until(|| owner.is_quiet());
    assert_eq!(service.probe().0, 0);
    assert!(scheduler.reusable_after_failure());
    scheduler.wait();
}

#[test]
fn late_binding_range_and_capacity_rejections_do_not_lose_tickets() {
    let scheduler = Scheduler::new(1, Arc::default());
    let owner = Arc::new(RootInvocation::default());
    let invalid = scheduler.produce_deadline(None, 60_001, reserve(&owner));
    assert_eq!(probe_resume(invalid), (0, false, true));
    assert!(scheduler.timers.get().is_none());
    assert!(scheduler.reusable_after_failure());

    let earlier = Instant::now() + Duration::from_secs(30);
    let other = scheduler.schedule_deadline(None, earlier, reserve(&owner));
    let service = scheduler.timers.get().unwrap();
    until(|| service.probe() == (1, Some(earlier)));
    let late = Arc::new(RootInvocation::default());
    let reservation = reserve(&late);
    // Close before any timer service is associated with this invocation.
    assert!(!late.close_and_wait(Instant::now(), None));
    assert!(late.reserve().is_none());
    let tail = scheduler.produce_deadline(None, 60_000, reservation);
    // No second cancellation pulse; register must notice the late bind.
    until(|| late.is_quiet());
    assert_eq!(probe_resume(tail), (0, true, false));
    assert_eq!(probe_scope(other), (0, false, false));

    for _ in 1..256 {
        let accepted = scheduler.schedule_deadline(None, earlier, reserve(&owner));
        assert_eq!(probe_scope(accepted), (0, false, false));
    }
    let refused = scheduler.produce_deadline(None, 60_000, reserve(&owner));
    assert_eq!(probe_resume(refused), (0, false, true));
    assert_eq!(service.probe().0, 256);
    assert_eq!(scheduler.state.pending.load(Ordering::SeqCst), 256);
    assert!(owner.close_and_wait(Instant::now() + LIMIT, Some(&scheduler)));
    assert_eq!(probe_resume(refused), (0, false, true));
    assert_eq!(probe_task_registry(scheduler.identity()), (0, 259, 0, 0));
    assert_eq!(service.probe().0, 0);
    assert!(scheduler.reusable_after_failure());
    scheduler.wait();
}
