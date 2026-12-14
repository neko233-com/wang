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
    CancelStaged,
    Capacity,
}

enum Layout {
    Empty,
    Sparse,
    Mixed,
}

impl Layout {
    fn text(&self) -> &'static str {
        match self {
            Self::Empty => include_str!("../../../../tests/support/typed_async_pipeline.wang.txt"),
            Self::Sparse => include_str!("../../../../tests/support/typed_async_sparse.wang.txt"),
            Self::Mixed => include_str!("../../../../tests/support/typed_async_live.wang.txt"),
        }
    }

    fn check_slots(&self, frame: &ResumeJob, path: Path) {
        use SendValue::{Bool, Int};
        let s = &frame.spills;
        match self {
            Self::Empty => assert!(s.iter().all(Option::is_none)),
            Self::Sparse => {
                assert!(matches!(s[0], Some(Int(16))));
                assert!(s[1..].iter().all(Option::is_none));
            }
            Self::Mixed => {
                if path == Path::FailChild {
                    assert!(matches!(
                        s,
                        [
                            Some(Int(6)),
                            Some(Bool(true)),
                            Some(Int(-4)),
                            Some(Int(3)),
                            Some(Int(-1)),
                            Some(Int(-19)),
                            Some(Int(-29)),
                            Some(Int(2)),
                            Some(Int(1)),
                            Some(Bool(false)),
                            None,
                            None
                        ]
                    ));
                } else {
                    assert!(matches!(
                        s,
                        [
                            Some(Int(12)),
                            Some(Bool(true)),
                            Some(Int(-1)),
                            Some(Int(6)),
                            Some(Int(-4)),
                            Some(Int(-16)),
                            Some(Int(-26)),
                            Some(Int(5)),
                            Some(Int(16)),
                            Some(Bool(true)),
                            None,
                            None
                        ]
                    ));
                }
                if path == Path::Ready {
                    // Validate copies only; never inject data into the delivery.
                    let plan = frame.program.continuation("m0::measure").unwrap();
                    let child = plan.child_start.as_ref().unwrap();
                    for (slot, bad) in [
                        (0, Some(Int(i64::from(i32::MAX) + 1))),
                        (0, Some(Bool(true))),
                        (1, Some(Int(1))),
                        (9, None),
                        (10, Some(Int(0))),
                    ] {
                        let mut copy = (*s).clone();
                        copy[slot] = bad;
                        assert!(!ChildSnapshot::valid(child, &copy));
                    }
                }
            }
        }
    }

    fn sent(&self, path: Path) -> i64 {
        match (self, path) {
            (Self::Empty, Path::Ready) => 15,
            (Self::Empty, Path::CancelChild) => -1,
            (Self::Empty, Path::FailChild) => -2,
            (Self::Sparse, Path::Ready) => 44,
            (Self::Mixed, Path::Ready) => 60,
            (Self::Mixed, Path::CancelChild) => 16,
            (Self::Mixed, Path::FailChild) => -20,
            (Self::Mixed, Path::Capacity) => 4,
            _ => panic!("no send on this path"),
        }
    }
}

fn run(path: Path) {
    exercise(Layout::Empty, path);
}

fn exercise(layout: Layout, path: Path) {
    let (source, _) = layout.text().split_once("Assert(job.Join());").unwrap();
    let mut source = format!("{source}}}");
    if path == Path::FailPrefix {
        source = source
            .replace("seed * 2", "seed / seed")
            .replace("seed % 2 == 0", "seed / seed == 0")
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
    let mut reserved = Vec::new();
    if path == Path::Capacity {
        // Reserve actual frame tickets, not 255 workers or fabricated states.
        for _ in 1..crate::ir::MAX_RESUMABLE_TASKS {
            let (id, flag) = create_task_state(None, None, pool.identity());
            reserved.push(
                pool.prepare_resume(
                    project.clone(),
                    project.entry,
                    "ratio".into(),
                    [Some(SendValue::Int(1)), None, None, None],
                    std::array::from_fn(|_| None),
                    id,
                    flag,
                )
                .unwrap(),
            );
        }
    }
    let reservations = reserved.len();
    vm.run_function(project.entry, "main", vec![]).unwrap();
    let next = || pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
    let mut start = next();
    let Work::Resumed(parent, ResumeDelivery::Start) = &mut start else {
        panic!("missing parent start")
    };
    let owner = parent.id;
    let ticket = std::ptr::from_ref(&parent.ticket);
    assert!(parent.spills.iter().all(Option::is_none));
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
    if path == Path::CancelStaged {
        let (arrive, arrived) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        parent.after_step = Some((0, arrive, resume));
        assert!(pool.enqueue(start));
        held.send(()).unwrap();
        arrived.recv_timeout(TIMEOUT).unwrap();
        assert_eq!(probe_scope(owner), (0, false, false));
        assert!(cancel_resume_probe(owner));
        held = hold_worker(&pool, Some(release));
    } else {
        assert!(pool.enqueue(start));
        held = hold_worker(&pool, Some(held));
    }
    for frame in reserved {
        frame.discard(false);
    }
    assert!(matches!(read(), Value::Void));
    let prefix_fault = path == Path::FailPrefix;
    let fault = matches!(path, Path::FailChild | Path::Capacity);
    let cancelled = path == Path::CancelChild;
    let stop = matches!(path, Path::CancelWaiter | Path::CancelStaged);
    let no_child = prefix_fault || path == Path::CancelStaged;
    let divisor = if matches!(layout, Layout::Empty) {
        6
    } else {
        3
    };
    if !no_child && path != Path::Capacity {
        let queued = next();
        let Work::Resumed(frame, ResumeDelivery::Start) = &queued else {
            panic!("missing child start")
        };
        let child = frame.id;
        assert_ne!(child, owner);
        assert!(Arc::ptr_eq(&frame.program, &project) && Arc::ptr_eq(&frame.ticket.0, &pool));
        assert!(frame.cancel.includes(&cancel));
        let expected = if fault { 0 } else { divisor };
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
        assert_eq!(probe_scope(child), (0, true, true));
        assert_eq!(probe_resume(child), (0, cancelled, fault));
    }
    if !no_child {
        let wake = next();
        let Work::Resumed(frame, ResumeDelivery::Ready(result)) = &wake else {
            panic!("missing terminal delivery")
        };
        assert_eq!(probe_scope(owner), (0, false, false));
        assert_eq!((frame.id, frame.pc.number()), (owner, 1));
        assert!(Arc::ptr_eq(&frame.cancel, &cancel) && !cancel.is_cancelled());
        assert_eq!(ticket, std::ptr::from_ref(&frame.ticket));
        layout.check_slots(frame, path);
        assert_eq!(pool.state.pending.load(Ordering::SeqCst), 1);
        assert!(matches!(read(), Value::Void));
        match path {
            Path::CancelChild => assert!(matches!(
                result,
                ResumeJoin::Terminal(TaskOutcome::Cancelled)
            )),
            Path::FailChild | Path::Capacity => {
                assert!(matches!(result, ResumeJoin::Terminal(TaskOutcome::Failed)))
            }
            Path::Ready | Path::CancelWaiter => {
                assert!(matches!(result, ResumeJoin::ReadyI32(n) if i64::from(*n) == 84 / divisor))
            }
            Path::FailPrefix | Path::CancelStaged => unreachable!(),
        }
        if stop {
            assert!(cancel_resume_probe(owner));
        }
        assert!(pool.enqueue(wake));
        held = hold_worker(&pool, Some(held));
        if !stop {
            let expected = layout.sent(path);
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
        (0, reservations + if no_child { 1 } else { 2 }, 0, 0)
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

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_pipeline_stages_only_ordered_live_scalars_on_all_three_deliveries() {
    assert!(crate::ir::TYPED_ASYNC_ENABLED);
    exercise(Layout::Sparse, Path::Ready);
    for path in [Path::Ready, Path::FailChild, Path::CancelChild] {
        exercise(Layout::Mixed, path);
    }
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_pipeline_releases_staging_and_handles_real_admission_failure() {
    assert!(crate::ir::TYPED_ASYNC_ENABLED);
    for path in [
        Path::FailPrefix,
        Path::CancelStaged,
        Path::CancelWaiter,
        Path::Capacity,
    ] {
        exercise(Layout::Mixed, path);
    }
}

// Separate PC0 from registration to force publication first, without a
// scheduler hook. Real child jobs run on the worker; no result is supplied.
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_pipeline_binds_early_terminal_only_to_the_original_waiter() {
    assert!(crate::ir::TYPED_ASYNC_ENABLED);
    let (source, _) = Layout::Mixed
        .text()
        .split_once("Assert(job.Join());")
        .unwrap();
    let project = checked(&format!("{source}}}"));
    let pool = Scheduler::new(1, Arc::default());
    let mut root = Vm::new(crate::host::BufferHost::default());
    root.attach_scheduler(pool.clone());
    root.mark_worker();
    root.load(project.clone(), false).unwrap();
    let mut held = hold_worker(&pool, None);
    for _ in 0..3 {
        root.run_function(project.entry, "main", vec![]).unwrap();
    }
    let next = || pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
    let mut pending = Vec::new();
    for _ in 0..3 {
        let Work::Resumed(parent, ResumeDelivery::Start) = next() else {
            panic!("missing parent")
        };
        let mut vm = Vm::new(StdHost::new());
        vm.attach_scheduler(pool.clone());
        vm.mark_worker();
        vm.enter_task(Some(parent.id), parent.cancel.clone());
        vm.set_fallible_task(true);
        vm.load_resume_project(parent.program.clone());
        let ResumeStep::ChildI32 {
            module,
            name,
            argument,
            snapshot,
        } = vm
            .run_resume_start(parent.module, &parent.name, &parent.captures)
            .unwrap()
        else {
            panic!("missing checked start")
        };
        let child = pool.admit_resume(
            parent.program.clone(),
            module,
            name,
            [Some(SendValue::Int(i64::from(argument))), None, None, None],
            std::array::from_fn(|_| None),
            Some(parent.id),
            None,
            None,
            None,
        );
        assert_eq!(probe_scope(parent.id), (1, false, false));
        pending.push((parent, child, snapshot));
    }
    held = hold_worker(&pool, Some(held));
    assert_eq!(probe_task_registry(pool.identity()), (3, 3, 0, 0));
    let owner = pending[0].0.id;
    let first = pending[0].1;
    let mut outputs = Vec::new();
    for (i, (frame, child, snapshot)) in pending.into_iter().enumerate() {
        let id = frame.id;
        outputs.push(frame.captures[1].clone().unwrap().into_value());
        assert_eq!(probe_scope(child), (0, true, true));
        assert_eq!(probe_scope(id), (0, false, false));
        if i == 2 {
            assert!(cancel_resume_probe(id));
        }
        // Identical program, pool and values are not enough: #1 must not
        // consume #0's actual terminal child. #2 cancelled before commit.
        let target = if i == 1 { first } else { child };
        crate::builtins::register_child_resume(id, target, frame, snapshot);
        if i != 0 {
            assert_eq!(probe_resume(id), (0, i == 2, i == 1));
        }
    }
    let ready = next();
    let Work::Resumed(frame, ResumeDelivery::Ready(ResumeJoin::ReadyI32(28))) = &ready else {
        panic!("missing early Ready")
    };
    assert_eq!(frame.id, owner);
    Layout::Mixed.check_slots(frame, Path::Ready);
    assert!(pool.rx.lock().unwrap().try_recv().is_err());
    assert!(pool.enqueue(ready));
    held = hold_worker(&pool, Some(held));
    for (i, out) in outputs.into_iter().enumerate() {
        let mut read = || {
            call_method(
                &mut root,
                "TryReceive",
                out.clone(),
                vec![],
                project.entry,
                Span::default(),
            )
            .unwrap()
        };
        if i == 0 {
            assert!(matches!(read(), Value::Int(60)));
        }
        assert!(matches!(read(), Value::Void));
    }
    assert_eq!(probe_resume(owner), (0, false, false));
    assert_eq!(probe_task_registry(pool.identity()), (0, 6, 0, 0));
    assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
    assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
    assert!(pool.rx.lock().unwrap().try_recv().is_err());
    held.send(()).unwrap();
    drop(root);
    close_pool(pool);
}
