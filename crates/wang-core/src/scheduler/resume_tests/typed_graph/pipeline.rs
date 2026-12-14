//! Observe real FIFO registrations with one pool worker. The harness replaces
//! only main's blocking observation; it never supplies a continuation result.
use super::*;
use crate::{builtins::call_method, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Path {
    Ready,
    CancelChild,
    CancelWaiter,
    FailChild,
    FailPrefix,
}

fn run(path: Path) {
    let (source, _) = include_str!("../../../../tests/support/typed_async_pipeline.wang.txt")
        .split_once("Assert(job.Join());")
        .unwrap();
    let mut source = format!("{source}}}");
    if path == Path::FailPrefix {
        source = source
            .replace("seed * 2", "seed / seed")
            .replace("measure(4, out)", "measure(0, out)");
    } else if path == Path::FailChild {
        source = source.replace("measure(4, out)", "measure(1, out)");
    }
    let project = checked(&source);
    let pool = Scheduler::new(1, Arc::default());
    let mut vm = Vm::new(crate::host::BufferHost::default());
    vm.attach_scheduler(pool.clone());
    vm.mark_worker(); // drain explicitly, after the queue observations
    vm.load(project.clone(), false).unwrap();
    let mut held = hold_worker(&pool, None);
    vm.run_function(project.entry, "main", vec![]).unwrap();
    let next = || pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
    let start = next();
    let Work::Resumed(parent, ResumeDelivery::Start) = &start else {
        panic!("missing parent start")
    };
    let owner = parent.id;
    let cancel = parent.cancel.clone();
    let out = parent.captures[1].clone().unwrap().into_value();
    let mut read = || {
        call_method(
            &mut vm,
            "TryReceive",
            out.clone(),
            vec![],
            project.entry,
            Span::default(),
        )
        .unwrap()
    };
    assert!(pool.enqueue(start));
    held = hold_worker(&pool, Some(held));
    assert!(matches!(read(), Value::Void));
    let prefix_fault = path == Path::FailPrefix;
    let fault = path == Path::FailChild;
    let cancelled = path == Path::CancelChild;
    let stop = path == Path::CancelWaiter;
    if !prefix_fault {
        let queued = next();
        let Work::Resumed(frame, ResumeDelivery::Start) = &queued else {
            panic!("missing child start")
        };
        let child = frame.id;
        assert_ne!(child, owner);
        assert!(Arc::ptr_eq(&frame.program, &project) && Arc::ptr_eq(&frame.ticket.0, &pool));
        assert!(frame.cancel.includes(&cancel));
        let expected = if fault { 0 } else { 6 };
        assert!(
            matches!(&frame.captures, [Some(SendValue::Int(n)), None, None, None] if *n == expected)
        );
        assert_eq!(probe_task_registry(pool.identity()), (2, 0, 1, 0));
        assert_eq!(probe_scope(owner), (1, false, false));
        assert_eq!(probe_resume(child), (1, false, false));
        assert_eq!(pool.state.pending.load(Ordering::SeqCst), 2);
        assert!(pool.rx.lock().unwrap().try_recv().is_err());
        if cancelled {
            // Real cancellation after registration and before the only
            // worker is released. Do not cancel the waiting parent.
            assert!(cancel_resume_probe(child));
            assert!(frame.cancel.is_cancelled());
        }
        assert!(!cancel.is_cancelled());
        assert!(pool.enqueue(queued));
        held = hold_worker(&pool, Some(held));
        let wake = next();
        let Work::Resumed(frame, ResumeDelivery::Ready(result)) = &wake else {
            panic!("missing terminal delivery")
        };
        assert_eq!(probe_scope(child), (0, true, true));
        assert_eq!(probe_resume(child), (0, cancelled, fault));
        assert_eq!(probe_scope(owner), (0, false, false));
        assert_eq!((frame.id, frame.pc.number()), (owner, 1));
        assert!(Arc::ptr_eq(&frame.cancel, &cancel) && !cancel.is_cancelled());
        assert!(frame.spills.iter().all(Option::is_none));
        assert_eq!(pool.state.pending.load(Ordering::SeqCst), 1);
        assert!(matches!(read(), Value::Void));
        match path {
            Path::CancelChild => assert!(matches!(
                result,
                ResumeJoin::Terminal(TaskOutcome::Cancelled)
            )),
            Path::FailChild => assert!(matches!(result, ResumeJoin::Terminal(TaskOutcome::Failed))),
            Path::Ready | Path::CancelWaiter => assert!(matches!(result, ResumeJoin::ReadyI32(14))),
            Path::FailPrefix => unreachable!(),
        }
        if stop {
            assert!(cancel_resume_probe(owner));
        }
        assert!(pool.enqueue(wake));
        held = hold_worker(&pool, Some(held));
        if !stop {
            let expected = if cancelled {
                -1
            } else if fault {
                -2
            } else {
                15
            };
            assert!(matches!(read(), Value::Int(n) if n == expected));
        }
    }
    // Two channel slots expose a second send; registry counts also catch a
    // repeated PC0 even if that send were suppressed by the tail.
    assert!(matches!(read(), Value::Void));
    assert_eq!(probe_scope(owner), (0, true, true));
    assert_eq!(
        probe_resume(owner),
        (0, cancelled || stop, fault || prefix_fault)
    );
    assert_eq!(
        probe_task_registry(pool.identity()),
        (0, if prefix_fault { 1 } else { 2 }, 0, 0)
    );
    assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
    assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
    assert_eq!(pool.workers.load(Ordering::SeqCst), 1);
    assert!(pool.rx.lock().unwrap().try_recv().is_err());
    held.send(()).unwrap();
    drop(vm);
    close_pool(pool);
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_pipeline_delivers_once_to_the_live_parent() {
    assert!(crate::ir::TYPED_ASYNC_ENABLED);
    for path in [Path::Ready, Path::CancelChild, Path::CancelWaiter] {
        run(path);
    }
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_pipeline_faults_before_and_after_child_admission() {
    assert!(crate::ir::TYPED_ASYNC_ENABLED);
    for path in [Path::FailPrefix, Path::FailChild] {
        run(path);
    }
}
