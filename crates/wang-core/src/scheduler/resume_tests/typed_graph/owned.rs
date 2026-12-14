//! Private combined VM witness. Only the owned error case pauses a real
//! ready frame; the normal graph is the existing S3.1 source, unchanged.
use super::*;
use crate::{
    builtins::{call_method, capture_dormant_cancel, TaskSlot},
    host::BufferHost,
    Host, Value,
};

const SERIAL: &str = include_str!("../../../../tests/support/typed_async_serial_argument.wang.txt");
const UNIT: &str = r#"
    fn empty() {}
    async fn observer(target: Task, out: Channel<int>) {
        let result = await target;
        let completed = match (result) {
            TaskOutcome.Ready() => true,
            TaskOutcome.Cancelled() => false,
            TaskOutcome.Failed() => false
        };
        if completed { out.TrySend(5); } else { out.TrySend(7); }
    }
    fn main() {
        let target = Task.Launch(empty);
        let out: Channel<int> = Channel.Create(1);
        let job = observer(target, out);
        Assert(job.Join());
        AssertEq(out.Len(), 1);
    }
"#;

struct Paused {
    pool: Arc<Scheduler>,
    release: Option<mpsc::Sender<()>>,
    witness: Option<(Arc<RootInvocation>, i64, i64, std::sync::Weak<TaskSlot>, Value)>,
}

impl Drop for Paused {
    fn drop(&mut self) {
        // Also on an early assertion or unexpected diagnostic.
        if let Some(gate) = self.release.take() {
            let _ = gate.send(());
        }
    }
}

impl Host for Paused {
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
        assert!(args.is_empty() && self.witness.is_none());
        let pool = &self.pool;
        let next = || pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();

        let start = next();
        let Work::Resumed(frame, ResumeDelivery::Start) = &start else { panic!("no parent"); };
        let parent = frame.id;
        let owner = frame.admission.as_ref().unwrap().owner();
        let ticket = std::ptr::from_ref(&frame.ticket);
        let output = frame.captures[1].clone().unwrap().into_value();
        assert!(pool.enqueue(start));
        self.release = Some(hold_worker(pool, self.release.take()));

        let first = next();
        let Work::Resumed(frame, ResumeDelivery::Start) = &first else { panic!("no first child"); };
        let child = frame.id;
        assert_ne!(child, parent);
        assert!(Arc::ptr_eq(&owner, &frame.admission.as_ref().unwrap().owner()));
        assert_eq!(probe_scope(parent), (1, false, false));
        assert_eq!(probe_resume(child), (1, false, false));
        let stale = capture_dormant_cancel(parent);
        assert!(pool.enqueue(first));
        self.release = Some(hold_worker(pool, self.release.take()));

        let mut wake = next();
        let Work::Resumed(frame, ResumeDelivery::Ready(ResumeJoin::ReadyI32(28))) = &mut wake
            else { panic!("no real first result"); };
        assert_eq!((frame.id, frame.pc.number()), (parent, 1));
        assert_eq!(ticket, std::ptr::from_ref(&frame.ticket));
        assert!(Arc::ptr_eq(&owner, &frame.admission.as_ref().unwrap().owner()));
        let pin = frame.serial.as_ref().unwrap().probe_claim(child, 1);
        let (signal, arrived) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        frame.after_step = Some((1, signal, wait));
        assert!(pool.enqueue(wake));
        self.release.replace(release).unwrap().send(()).unwrap();
        arrived.recv_timeout(TIMEOUT).unwrap();
        // The worker consumed the first claim and evaluated the real
        // second operand. No second child has been committed.
        stale();
        assert_eq!(pin.strong_count(), 2);
        assert_eq!(probe_task_registry(pool.identity()), (1, 1, 0, 0));
        assert_eq!(pool.state.pending.load(Ordering::SeqCst), 1);
        self.witness = Some((owner, parent, child, pin, output));
        Ok(Value::Void)
    }
}

fn drained(pool: &Scheduler, terminal: usize) {
    assert_eq!(probe_task_registry(pool.identity()), (0, terminal, 0, 0));
    assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
    assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
    assert!(pool.reusable_after_failure());
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 only, VM root budget is local to this test"]
fn s31_private_root_serial_retirement() {
    assert!(crate::ir::TYPED_ASYNC_ENABLED);
    assert_ne!(option_env!("WANG_VM_ROOT_QUIESCENCE"), Some("1"));

    let pool = Scheduler::new(1, Arc::default());
    let mut vm = Vm::new(BufferHost::default());
    vm.attach_scheduler(pool.clone());
    vm.root_budget = Some(Duration::ZERO);
    vm.load(checked(SERIAL), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "28\n46\n");
    drained(&pool, 3);
    drop(vm);
    close_pool(pool);

    // Keep both typed workers, the launch and every checked operand intact.
    let (prefix, _) = SERIAL.split_once("Assert(job.Join());").unwrap();
    let source = format!(r#"{prefix}
            observe();
            Panic("stop after first");
        }}
        extern fn observe();
        fn alive() -> int {{ return 42; }}
    "#);
    let project = checked(&source);
    let pool = Scheduler::new(1, Arc::default());
    let mut vm = Vm::new(Paused {
        pool: pool.clone(),
        release: Some(hold_worker(&pool, None)),
        witness: None,
    });
    vm.attach_scheduler(pool.clone());
    vm.root_budget = Some(Duration::ZERO);
    vm.load(project, false).unwrap();
    let errors = vm.run().unwrap_err();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert_eq!(errors[0].message, "runtime error: stop after first");
    assert!(errors[1].message.contains("root cleanup timed out"));
    let (owner, parent, child, pin, output) = vm.host().witness.take().unwrap();
    assert!(!owner.is_quiet());
    let blocked = vm.run_function(0, "alive", vec![]).unwrap_err();
    assert!(blocked[0].message.contains("reuse refused"));
    vm.host().release.take().unwrap().send(()).unwrap();
    let until = Instant::now() + TIMEOUT;
    while !owner.is_quiet() {
        assert!(Instant::now() < until, "parent did not retire");
        std::thread::yield_now();
    }
    drained(&pool, 2);
    assert_eq!(pin.strong_count(), 1);
    assert_eq!(probe_resume(parent), (0, true, false));
    assert_eq!(probe_resume(child), (0, false, false));
    assert!(matches!(vm.run_function(0, "alive", vec![]).unwrap(), Value::Int(42)));
    let mut read = || {
        call_method(&mut vm, "TryReceive", output.clone(), vec![], 0, Span::default()).unwrap()
    };
    assert!(matches!(read(), Value::Int(28)));
    assert!(matches!(read(), Value::Void));
    drop(vm);
    close_pool(pool);

    // The unowned graph is legal. Its *first* operation is an ordinary
    // launch; refusing only the later observer would leave a registry row.
    let pool = Scheduler::new(1, Arc::default());
    let mut vm = Vm::new(BufferHost::default());
    vm.attach_scheduler(pool.clone());
    vm.root_budget = Some(Duration::ZERO);
    vm.load(checked(UNIT), false).unwrap();
    let errors = vm.run().unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code.as_deref(), Some("E_VM_ROOT_ROLE"));
    drained(&pool, 0);
    vm.root_budget = None;
    assert_eq!(vm.run().unwrap(), 0);
    drained(&pool, 2);
    drop(vm);
    close_pool(pool);
}
