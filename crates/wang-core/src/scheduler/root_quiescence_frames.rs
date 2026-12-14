//! One logical frame per admission, not one per wait or PC. Test gates use
//! dedicated one-worker schedulers; no global idle wait with a blocked gate.
use super::*;
use crate::{
    builtins::{
        create_task_state, probe_parked, probe_resume, probe_resume_slot, probe_scope,
        probe_task_registry, register_resume, resume_target, task_finish, task_object,
        wake_root_resumes, TaskSlot,
    },
    driver::build_sources,
    host::BufferHost,
    value::Shared,
    Host, Span, Value,
};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(5);
const PAIR: &str = r#"
    async fn pair(first: Task, second: Task, pin: Arc<int>) {
        let a = await first.Join();
        let held = pin.Clone();
        let b = await second.Join();
        let read = held.Get();
    }
    fn start(first: Task, second: Task, pin: Arc<int>) -> Task {
        return Task.LaunchResumable(pair, first, second, pin);
    }
    fn main() {}
"#;
const TIMER: &str = r#"
    async fn tick(ms: int32, output: Channel<int64>, pin: Arc<int64>) {
        let timer = Task.AfterMs(ms);
        let ready = await timer.Join();
        if ready { output.TrySend(pin.Get()); } else { output.TrySend(-1); }
    }
    fn start(ms: int32, output: Channel<int64>, pin: Arc<int64>) -> Task {
        return Task.LaunchResumable(tick, ms, output, pin);
    }
    fn output() -> Channel<int64> { return Channel.Create(1); }
    fn count(out: Channel<int64>) -> int64 { return out.Len(); }
"#;

fn program(src: &str) -> Arc<CheckedProject> {
    build_sources("frame.wang", &[("frame.wang".into(), src.into())]).unwrap()
}

fn until(mut condition: impl FnMut() -> bool) {
    let end = Instant::now() + LIMIT;
    while !condition() {
        assert!(Instant::now() < end, "frame milestone missed");
        std::thread::yield_now();
    }
}

fn counts(s: &Scheduler, frames: usize, pending: usize) {
    assert_eq!(s.workers.load(Ordering::SeqCst), 1);
    assert_eq!(s.resumable.load(Ordering::SeqCst), frames);
    assert_eq!(s.state.pending.load(Ordering::SeqCst), pending);
}

fn task(value: &Value) -> i64 {
    match SendValue::from_value(value).unwrap() {
        SendValue::Handle { name, id } if name == "Task" => id,
        _ => panic!("missing task handle"),
    }
}

fn worker(
    s: &Arc<Scheduler>,
    project: Arc<CheckedProject>,
    owner: &Arc<RootInvocation>,
) -> Vm<BufferHost> {
    let mut vm = Vm::new(BufferHost::default());
    vm.attach_scheduler(s.clone());
    vm.mark_worker();
    vm.inherit_root(owner.clone());
    vm.load(project, false).unwrap();
    vm
}

#[test]
fn dormant_pc2_closes_only_one_owner_and_cannot_be_replayed() {
    let s = Scheduler::new(1, Arc::default());
    let project = program(PAIR);
    let a = Arc::new(RootInvocation::default());
    let b = Arc::new(RootInvocation::default());
    let mut va = worker(&s, project.clone(), &a);
    let mut vb = worker(&s, project, &b);
    let (first, unrelated_flag) = create_task_state(None, None, s.identity());
    let last = create_task_state(None, None, s.identity()).0;
    let pin = Arc::new(Mutex::new(Shared::Int(7)));
    let launch = |vm: &mut Vm<BufferHost>, id| {
        vm.run_function(
            0,
            "start",
            vec![task_object(id), task_object(last), Value::Arc(pin.clone())],
        )
    };
    let x = task(&launch(&mut va, first).unwrap());
    let y = task(&launch(&mut vb, first).unwrap());
    let (_, replay_pc1) = probe_parked(x).unwrap();
    assert_eq!(probe_resume(first).0, 2);
    task_finish(first);
    until(|| probe_resume(last).0 == 2);
    let (_, replay_pc2) = probe_parked(x).unwrap();
    replay_pc1();
    wake_root_resumes(&[(y, unrelated_flag)]);
    assert_eq!(probe_resume(last).0, 2);
    // One captured Arc and one cloned spill per frame, plus our own pin.
    assert_eq!(Arc::strong_count(&pin), 5);
    counts(&s, 2, 2);
    assert!(a.close_and_wait(Instant::now() + LIMIT, Some(&s)));
    replay_pc2();
    assert!(probe_parked(x).is_none());
    assert_eq!(probe_scope(x), (0, true, true));
    assert_eq!(probe_resume(x), (0, true, false));
    assert_eq!(probe_resume(last), (1, false, false));
    assert_eq!(probe_scope(y), (0, false, false));
    assert_eq!(Arc::strong_count(&pin), 3);
    counts(&s, 1, 1);
    assert!(launch(&mut va, last).unwrap_err()[0]
        .message
        .contains("root admission closed"));
    assert_eq!(probe_task_registry(s.identity()), (2, 2, 0, 0));

    // A full slot table still creates one real failed handle, never a
    // pending reservation. Fill from a third owner, then remove only it.
    let c = Arc::new(RootInvocation::default());
    let mut vc = worker(&s, program(PAIR), &c);
    let limit = crate::ir::MAX_RESUMABLE_TASKS;
    for _ in 1..limit {
        launch(&mut vc, last).unwrap();
    }
    let failed = task(&launch(&mut vc, last).unwrap());
    assert_eq!(probe_resume(failed), (0, false, true));
    assert_eq!(probe_resume(last).0, limit);
    counts(&s, limit, limit);
    assert!(c.close_and_wait(Instant::now() + LIMIT, Some(&s)));
    assert_eq!(probe_resume(failed), (0, false, true));
    assert_eq!(probe_resume(last).0, 1);
    counts(&s, 1, 1);
    task_finish(last);
    until(|| s.state.pending.load(Ordering::SeqCst) == 0);
    assert!(b.close_and_wait(Instant::now() + LIMIT, Some(&s)));
    assert_eq!(probe_scope(y), (0, true, true));
    assert_eq!(probe_resume(y), (0, false, false));
    assert_eq!(probe_resume(last), (0, false, false));
    assert_eq!(Arc::strong_count(&pin), 1);
    assert_eq!(probe_task_registry(s.identity()), (0, limit + 4, 0, 0));
    counts(&s, 0, 0);
}

#[test]
fn sealing_before_bind_in_queue_or_between_epochs_never_orphans_a_frame() {
    let pair = program(PAIR);
    let timer = program(&format!("{TIMER} fn main() {{}}"));
    for phase in [
        "before-bind",
        "queued",
        "after-pc1",
        "before-producer",
        "during-producer",
    ] {
        let s = Scheduler::new(1, Arc::default());
        let owner = Arc::new(RootInvocation::default());
        let pin = Arc::new(Mutex::new(Shared::Int(7)));
        let admission = owner.reserve().unwrap();
        let (id, cancel) = create_task_state(None, None, s.identity());
        let deadline = phase.ends_with("producer");
        let mut ids = Vec::new();
        let mut captures = std::array::from_fn(|_| None);
        let mut targets = std::array::from_fn(|_| None);
        let (project, name) = if deadline {
            let mut vm = worker(&s, timer.clone(), &owner);
            let out = vm.run_function(0, "output", vec![]).unwrap();
            captures[0] = Some(SendValue::Int(60000));
            captures[1] = Some(SendValue::from_value(&out).unwrap());
            (timer.clone(), "tick")
        } else {
            for index in 0..2 {
                let target = create_task_state(None, None, s.identity()).0;
                let arg = task_object(target);
                ids.push(target);
                captures[index] = Some(SendValue::from_value(&arg).unwrap());
                targets[index] =
                    Some(resume_target(&arg, s.identity(), 0, Span::default()).unwrap());
            }
            (pair.clone(), "pair")
        };
        captures[2] = Some(SendValue::Arc(pin.clone()));
        let first = targets[0].clone();
        let mut frame = s
            .prepare_resume(project, 0, name.into(), captures, targets, id, cancel)
            .unwrap();
        if phase == "before-bind" {
            assert!(!owner.close_and_wait(Instant::now(), Some(&s)));
        }
        frame.attach_invocation(admission);
        let (entered, arrived) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        if phase == "queued" {
            s.enqueue(Work::Probe(Box::new(move || {
                entered.send(()).unwrap();
                gate.recv_timeout(LIMIT).unwrap();
            })));
            arrived.recv_timeout(LIMIT).unwrap();
        } else if phase == "after-pc1" || phase == "before-producer" {
            frame.after_step = Some((usize::from(!deadline), entered, gate));
        }
        if let Some(target) = first {
            register_resume(target, id, frame);
            task_finish(ids[0]);
        } else {
            frame.begin();
        }
        match phase {
            "before-bind" => assert!(owner.is_quiet()),
            "during-producer" => {
                until(|| probe_parked(id).is_some());
                counts(&s, 1, 2);
                let service = s.timers.get().unwrap();
                let (published, retire) = service.pause_after_publish();
                assert!(!owner.close_and_wait(Instant::now(), Some(&s)));
                published.recv_timeout(LIMIT).unwrap();
                assert_eq!(probe_scope(id), (0, true, true));
                counts(&s, 0, 1);
                assert!(
                    !owner.is_quiet(),
                    "producer retired before timer accounting"
                );
                retire.send(()).unwrap();
            }
            _ => {
                if phase != "queued" {
                    arrived.recv_timeout(LIMIT).unwrap();
                }
                assert!(!owner.close_and_wait(Instant::now(), Some(&s)));
                counts(&s, 1, 1);
                assert!(!probe_scope(id).2);
                release.send(()).unwrap();
            }
        }
        until(|| owner.is_quiet());
        assert_eq!(probe_scope(id), (0, true, true));
        assert_eq!(probe_resume(id), (0, true, false));
        assert!(probe_parked(id).is_none());
        assert_eq!(Arc::strong_count(&pin), 1);
        counts(&s, 0, 0);
        if !deadline {
            assert_eq!(probe_resume(ids[1]), (0, false, false));
            task_finish(ids[1]);
        }
        if phase != "during-producer" {
            assert!(s.timers.get().is_none());
        }
        let total = if !deadline {
            3
        } else if phase == "during-producer" {
            2
        } else {
            1
        };
        assert_eq!(probe_task_registry(s.identity()), (0, total, 0, 0));
    }
}

struct Observer {
    scheduler: Arc<Scheduler>,
    frame: i64,
    child: Option<Arc<TaskSlot>>,
    output: Option<Value>,
}

impl Host for Observer {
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
        assert_eq!(name, "observe");
        self.frame = task(&args[0]);
        self.output = Some(args[1].clone());
        let s = &self.scheduler;
        if matches!(args[2], Value::Int(60000)) {
            until(|| {
                probe_parked(self.frame).is_some()
                    && s.timers.get().is_some_and(|queue| {
                        let (active, sleeping) = queue.probe();
                        active == 1 && sleeping.is_some()
                    })
            });
            let (child, _) = probe_parked(self.frame).unwrap();
            assert_eq!(probe_resume_slot(&child), (1, false, false));
            self.child = Some(child);
            assert_eq!(probe_scope(self.frame), (1, false, false));
            assert_eq!(probe_task_registry(s.identity()), (2, 0, 1, 0));
            counts(s, 1, 2);
        } else {
            until(|| s.state.pending.load(Ordering::SeqCst) == 0);
            assert_eq!(probe_resume(self.frame), (0, false, true));
            counts(s, 0, 0);
        }
        Ok(Value::Void)
    }
}

fn run_timer(ms: i64, fail: bool, budget: Option<Duration>) -> Vm<Observer> {
    let s = Scheduler::new(1, Arc::default());
    let mut vm = Vm::new(Observer {
        scheduler: s.clone(),
        frame: 0,
        child: None,
        output: None,
    });
    vm.attach_scheduler(s.clone());
    vm.root_budget = budget;
    let finish = if fail {
        r#"observe(frame, effects, delay); Panic("frame root fault"); return 9;"#
    } else {
        "return 7;"
    };
    let src = format!(
        r#"
        {TIMER}
        extern fn observe(frame: Task, effects: Channel<int64>, ms: int32);
        fn main() -> int {{
            let effects: Channel<int64> = Channel.Create(1);
            let pin: Arc<int64> = Arc.New(233);
            let delay: int32 = {ms};
            let frame = start(delay, effects, pin);
            {finish}
        }}
    "#
    );
    vm.load(program(&src), false).unwrap();
    if fail {
        assert!(budget.is_some());
        let errors = vm.run().unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].message, "runtime error: frame root fault");
    } else {
        assert_eq!(vm.run().unwrap(), 7);
    }
    assert_eq!(probe_task_registry(s.identity()), (0, 2, 0, 0));
    assert!(s.reusable_after_failure());
    counts(&s, 0, 0);
    vm
}

#[test]
fn real_root_fault_cancels_parked_timer_and_frame_before_vm_reuse() {
    let mut vm = run_timer(60000, true, Some(LIMIT));
    let host = vm.host();
    assert_eq!(probe_scope(host.frame), (0, true, true));
    assert_eq!(probe_resume(host.frame), (0, true, false));
    assert_eq!(
        probe_resume_slot(host.child.as_ref().unwrap()),
        (0, true, false)
    );
    assert_eq!(host.scheduler.timers.get().unwrap().probe(), (0, None));
    let output = host.output.clone().unwrap();
    assert!(matches!(
        vm.run_function(0, "count", vec![output]).unwrap(),
        Value::Int(0)
    ));
}

#[test]
fn rejected_child_stays_failed_across_root_fault_and_success_still_drains() {
    let mut vm = run_timer(60001, true, Some(LIMIT));
    let host = vm.host();
    assert_eq!(probe_scope(host.frame), (0, true, true));
    assert_eq!(probe_resume(host.frame), (0, false, true));
    assert!(host.scheduler.timers.get().is_none());
    let output = host.output.clone().unwrap();
    assert!(matches!(
        vm.run_function(0, "count", vec![output]).unwrap(),
        Value::Int(1)
    ));

    // No Join in main: the normal success drain must cover both tickets.
    for budget in [None, Some(Duration::ZERO)] {
        let mut vm = run_timer(1, false, budget);
        assert_eq!(vm.host().scheduler.timers.get().unwrap().probe(), (0, None));
    }
}
