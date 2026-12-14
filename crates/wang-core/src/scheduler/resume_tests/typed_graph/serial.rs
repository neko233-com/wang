//! One real FIFO worker; probe only at barriers or after the last owner
//! dropped. No fabricated terminal status, wakeup, callback, or result.
use super::*;
use crate::{
    builtins::{call_method, capture_dormant_cancel},
    Value,
};

mod cases {
    include!("../../../../tests/support/typed_async_serial_cases.rs");
}
const SERIAL: &str = include_str!("../../../../tests/support/typed_async_serial.wang.txt");
const ARGUMENT: &str =
    include_str!("../../../../tests/support/typed_async_serial_argument.wang.txt");

#[derive(PartialEq, Eq, Clone, Copy)]
enum Control {
    None,
    CancelFirst,
    CancelSecond,
    CancelStaged,
    CancelCommitted,
    AtCapacity,
    Trap,
    Choice,
    ChoiceTrap,
    SameLeaf,
    Full,
    Sparse,
}

fn check_layout(gate: Control, frame: &ResumeJob, seed: i64, first: i64) {
    use SendValue::{Bool, Int};
    let values = &frame.spills;
    let pc = frame.pc.number();
    let plan = frame.program.continuation("m0::measure").unwrap();
    let child = plan.child_site(frame.pc).unwrap();
    assert!(ChildSnapshot::valid(child, values));
    if pc == 1 {
        assert!(
            matches!(values, [Some(Int(k)),Some(Bool(true)),Some(Int(d)),..] if *k == seed + 2 && *d == seed - 1)
        );
    } else if gate == Control::Sparse {
        assert!(matches!(values, [None, None, None, Some(Int(11)), ..]));
    } else {
        assert!(
            matches!(values, [Some(Int(k)),Some(Int(x)),Some(Bool(g)),..] if *k == seed + 2 && *x == first && *g == (first > seed - 1))
        );
        // Layout A and B have the same mask, not the same types.
        assert!(!ChildSnapshot::valid(
            plan.child_site(crate::ir::ResumePc::FIRST).unwrap(),
            values
        ));
    }
    match gate {
        Control::Full => assert!(matches!(
            &values[3..],
            [
                Some(Int(4)),
                Some(Int(-4)),
                Some(Int(5)),
                Some(Int(-5)),
                Some(Int(8)),
                Some(Int(-8)),
                Some(Int(0)),
                None,
                None
            ]
        )),
        Control::Choice | Control::ChoiceTrap if pc == 1 => {
            assert!(matches!(&values[3..], [Some(Int(a)), Some(Int(b)), ..]
                if *a == 7 - seed && *b == seed - 4));
            assert!(values[5..].iter().all(Option::is_none));
        }
        Control::Sparse => {
            assert!(matches!(values[3], Some(Int(11))));
            assert!(values[4..].iter().all(Option::is_none));
        }
        _ => assert!(values[3..].iter().all(Option::is_none)),
    }
}

fn serial(seed: i64, gate: Control, expected: &[i64], terminal: TaskOutcome) {
    assert!(crate::ir::TYPED_ASYNC_ENABLED);
    let text = match gate {
        Control::Full => cases::full(),
        Control::Sparse => cases::sparse(),
        Control::Trap => SERIAL.replace("x - 7;", "(x - 7) / (seed - 4);"),
        Control::Choice => ARGUMENT.to_owned(),
        Control::ChoiceTrap => ARGUMENT.replace("x > 20", "x <= 20"),
        Control::SameLeaf => {
            let (ratio, rest) = SERIAL.split_once("async fn scale(").unwrap();
            let (_, measure) = rest.split_once("async fn measure(").unwrap();
            format!("{ratio}async fn measure({measure}").replace("scale(d);", "ratio(d);")
        }
        _ => SERIAL.to_owned(),
    };
    // Leave the entire worker program intact; observe main's channel via
    // nonblocking TryReceive rather than blocking this one-worker harness.
    let (prefix, _) = text.split_once("Assert(job.Join());").unwrap();
    let source = prefix.replace("measure(4, out)", &format!("measure({seed}, out)")) + "}";
    let project = checked(&source);
    let pool = Scheduler::new(1, Arc::default());
    let mut root = Vm::new(crate::host::BufferHost::default());
    root.attach_scheduler(pool.clone());
    root.mark_worker();
    root.load(project.clone(), false).unwrap();
    let mut hold = hold_worker(&pool, None);
    root.run_function(project.entry, "main", vec![]).unwrap();
    let next = || pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
    let start = next();
    let Work::Resumed(frame, ResumeDelivery::Start) = &start else {
        panic!("parent")
    };
    let owner = frame.id;
    let ticket = std::ptr::from_ref(&frame.ticket);
    let cancel = frame.cancel.clone();
    let out = frame.captures[1].clone().unwrap().into_value();
    assert!(frame.serial.is_none() && frame.spills.iter().all(Option::is_none));
    assert!(pool.enqueue(start));
    hold = hold_worker(&pool, Some(hold));
    let first = next();
    let Work::Resumed(frame, ResumeDelivery::Start) = &first else {
        panic!("first")
    };
    let one = frame.id;
    assert_ne!(one, owner);
    assert_eq!(probe_scope(owner), (1, false, false));
    assert_eq!(probe_resume(one), (1, false, false));
    assert!(frame.cancel.includes(&cancel));
    assert!(matches!(&frame.captures, [Some(SendValue::Int(d)),None,None,None] if *d == seed - 1));
    let stale = capture_dormant_cancel(owner);
    if gate == Control::CancelFirst {
        assert!(cancel_resume_probe(one));
    }
    assert!(pool.enqueue(first));
    hold = hold_worker(&pool, Some(hold));
    let mut wake = next();
    let Work::Resumed(frame, ResumeDelivery::Ready(delivery)) = &mut wake else {
        panic!("PC1")
    };
    assert_eq!((frame.id, frame.pc.number()), (owner, 1));
    assert_eq!(ticket, std::ptr::from_ref(&frame.ticket));
    assert!(!cancel.is_cancelled());
    assert_eq!(probe_scope(owner), (0, false, false));
    assert_eq!(probe_scope(one), (0, true, true));
    let first_pin = frame.serial.as_ref().unwrap().probe_claim(one, 1);
    assert_eq!(first_pin.strong_count(), 2); // task table + terminal pin
    match (gate, seed) {
        (Control::CancelFirst, _) => {
            assert_eq!(*delivery, ResumeJoin::Terminal(TaskOutcome::Cancelled))
        }
        (_, 1) => assert_eq!(*delivery, ResumeJoin::Terminal(TaskOutcome::Failed)),
        _ => assert_eq!(*delivery, ResumeJoin::ReadyI32(expected[0] as i32)),
    }
    check_layout(gate, frame, seed, expected[0]);
    let mut reservations = Vec::new();
    if gate == Control::AtCapacity {
        // Only virtual frames: no additional threads or synthetic failures.
        for _ in 1..crate::ir::MAX_RESUMABLE_TASKS {
            let (id, flag) = create_task_state(None, None, pool.identity());
            reservations.push(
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
    if gate == Control::CancelStaged {
        let (send, ready) = mpsc::channel();
        let (release, pause) = mpsc::channel();
        frame.after_step = Some((1, send, pause));
        assert!(pool.enqueue(wake));
        hold.send(()).unwrap();
        ready.recv_timeout(TIMEOUT).unwrap();
        assert_eq!(first_pin.strong_count(), 2); // logical consumption only
        assert_eq!(probe_task_registry(pool.identity()), (1, 1, 0, 0));
        assert!(cancel_resume_probe(owner));
        hold = hold_worker(&pool, Some(release));
    } else {
        assert!(pool.enqueue(wake));
        hold = hold_worker(&pool, Some(hold));
    }
    assert_eq!(first_pin.strong_count(), 1);
    let reserved = reservations.len();
    for frame in reservations {
        frame.discard(false);
    }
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
    assert!(matches!(read(),Value::Int(n) if n == expected[0]));
    assert!(matches!(read(), Value::Void));
    let launched = !matches!(gate, Control::CancelStaged | Control::Trap | Control::ChoiceTrap);
    let second = if launched && gate != Control::AtCapacity {
        let child = next();
        let Work::Resumed(frame, ResumeDelivery::Start) = &child else {
            panic!("second")
        };
        let id = frame.id;
        assert_ne!(id, one);
        assert_ne!(id, owner);
        assert_eq!(
            frame.name,
            if gate == Control::SameLeaf {
                "ratio"
            } else {
                "scale"
            }
        );
        let actual_argument = match (gate, seed) {
            (Control::Choice, 4) => 21,
            (Control::Choice, 7) => 28,
            _ => expected[0] - 7,
        };
        assert!(
            matches!(&frame.captures, [Some(SendValue::Int(d)),None,None,None] if *d == actual_argument)
        );
        assert!(frame.cancel.includes(&cancel));
        assert!(!cancel.is_cancelled());
        assert_eq!(probe_scope(owner), (1, false, false));
        assert_eq!(probe_resume(id), (1, false, false));
        stale(); // real registration, late cancel cannot unlink epoch 2
        assert_eq!(probe_resume(id), (1, false, false));
        assert_eq!(pool.state.pending.load(Ordering::SeqCst), 2);
        if gate == Control::CancelSecond {
            assert!(cancel_resume_probe(id));
            assert!(!cancel.is_cancelled());
        } else if gate == Control::CancelCommitted {
            assert!(cancel_resume_probe(owner));
            assert_eq!(probe_scope(owner), (1, true, false));
            assert!(frame.cancel.is_cancelled());
            assert_eq!(probe_resume(id).0, 0);
        }
        assert!(pool.enqueue(child));
        hold = hold_worker(&pool, Some(hold));
        assert_eq!(probe_scope(id), (0, true, true));
        Some(id)
    } else {
        None
    };
    if launched && gate != Control::CancelCommitted {
        let final_wake = next();
        let Work::Resumed(frame, ResumeDelivery::Ready(result)) = &final_wake else {
            panic!("PC2")
        };
        assert_eq!((frame.id, frame.pc.number()), (owner, 2));
        assert_eq!(ticket, std::ptr::from_ref(&frame.ticket));
        assert!(Arc::ptr_eq(&frame.cancel, &cancel) && !cancel.is_cancelled());
        let lease = frame.serial.as_ref().unwrap();
        let two = second.unwrap_or_else(|| lease.probe_child());
        assert_ne!(two, one);
        assert_ne!(two, owner);
        let last_pin = lease.probe_claim(two, 2);
        assert_eq!(last_pin.strong_count(), 2);
        check_layout(gate, frame, seed, expected[0]);
        match (gate, seed) {
            (Control::CancelSecond, _) => {
                assert_eq!(*result, ResumeJoin::Terminal(TaskOutcome::Cancelled))
            }
            (Control::AtCapacity, _) | (_, 13) => {
                assert_eq!(probe_resume(two), (0, false, true));
                assert_eq!(*result, ResumeJoin::Terminal(TaskOutcome::Failed));
            }
            _ => assert!(matches!(result, ResumeJoin::ReadyI32(_))),
        }
        assert_eq!(pool.state.pending.load(Ordering::SeqCst), 1);
        assert!(pool.enqueue(final_wake));
        hold = hold_worker(&pool, Some(hold));
        assert_eq!(last_pin.strong_count(), 1);
        assert!(matches!(read(),Value::Int(n) if n == expected[1]));
    }
    assert!(matches!(read(), Value::Void));
    assert_eq!(probe_scope(owner), (0, true, true));
    assert_eq!(
        probe_resume(owner),
        (
            0,
            terminal == TaskOutcome::Cancelled,
            terminal == TaskOutcome::Failed
        )
    );
    assert_eq!(
        probe_task_registry(pool.identity()),
        (0, reserved + 2 + usize::from(launched), 0, 0)
    );
    assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
    assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
    assert_eq!(pool.workers.load(Ordering::SeqCst), 1);
    assert!(pool.rx.lock().unwrap().try_recv().is_err());
    hold.send(()).unwrap();
    drop(root);
    close_pool(pool);
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_serial_advances_only_from_the_real_terminal_and_preserves_aggregate() {
    use TaskOutcome::*;
    serial(4, Control::None, &[28, 46], Completed);
    serial(1, Control::None, &[3, -57], Failed);
    serial(13, Control::None, &[7, -185], Failed);
    serial(4, Control::CancelFirst, &[4, -74], Cancelled);
    serial(4, Control::CancelSecond, &[28, -66], Cancelled);
    serial(1, Control::CancelSecond, &[3, -94], Failed);
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_serial_rotates_sparse_and_full_layouts_including_same_leaf() {
    use TaskOutcome::*;
    serial(4, Control::Full, &[28, 46], Completed);
    serial(4, Control::Sparse, &[28, 23], Completed);
    serial(4, Control::SameLeaf, &[28, 38], Completed);
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_serial_drops_staging_or_drains_the_real_second_child() {
    use TaskOutcome::*;
    serial(4, Control::CancelStaged, &[28], Cancelled);
    serial(4, Control::CancelCommitted, &[28], Cancelled);
    serial(4, Control::Trap, &[28], Failed);
    serial(4, Control::AtCapacity, &[28, -166], Failed);
}

// Opposite arms contain a real divide by zero on the two successful inputs.
// In the fault case PC1 has sent its first marker, but there must be no
// second registration, queued activation, retained observer or fresh output.
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn s31_true_argument_avoids_the_false_trap() {
    serial(4, Control::Choice, &[28, 46], TaskOutcome::Completed);
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn s31_false_argument_avoids_the_true_trap() {
    serial(7, Control::Choice, &[14, 32], TaskOutcome::Completed);
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn s31_argument_fault_never_registers_or_replays() {
    serial(4, Control::ChoiceTrap, &[28], TaskOutcome::Failed);
}

// Keep the first worker inside real Failed publication, after it enqueues
// PC1 but before it returns the parent's child ticket. The second worker
// can then complete the rest of the program without overtaking that gate.
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_serial_delayed_first_failure_cannot_be_lost_by_a_second_worker() {
    assert!(crate::ir::TYPED_ASYNC_ENABLED);
    let (prefix, _) = SERIAL.split_once("Assert(job.Join());").unwrap();
    let project = checked(&(prefix.replace("measure(4, out)", "measure(1, out)") + "}"));
    let pool = Scheduler::new(2, Arc::default());
    assert_eq!(pool.workers.load(Ordering::SeqCst), 2);
    let mut root = Vm::new(crate::host::BufferHost::default());
    root.attach_scheduler(pool.clone());
    root.mark_worker();
    root.load(project.clone(), false).unwrap();
    let a = hold_worker(&pool, None);
    let b = hold_worker(&pool, None);
    let next = || pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
    root.run_function(project.entry, "main", vec![]).unwrap();
    let start = next();
    let Work::Resumed(frame, ResumeDelivery::Start) = &start else {
        panic!("parent")
    };
    let owner = frame.id;
    let out = frame.captures[1].clone().unwrap().into_value();
    assert!(pool.enqueue(start));
    let a = hold_worker(&pool, Some(a));
    let first = next();
    let Work::Resumed(frame, ResumeDelivery::Start) = &first else {
        panic!("first")
    };
    let one = frame.id;
    let (arrived, release) = crate::builtins::pause_serial_publication(owner, one, pool.identity());
    assert!(pool.enqueue(first));
    a.send(()).unwrap();
    arrived.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(probe_resume(one), (0, false, true));
    assert_eq!(probe_scope(owner), (1, false, false));
    // PC1 runs while Failed has not yet been merged; failure is not
    // an external cancellation. Both child tickets must be outstanding.
    let b = hold_worker(&pool, Some(b));
    assert_eq!(probe_scope(owner), (2, false, false));
    let second = next();
    let Work::Resumed(frame, ResumeDelivery::Start) = &second else {
        panic!("second")
    };
    let two = frame.id;
    assert_ne!(one, two);
    assert_eq!(probe_resume(two), (1, false, false));
    assert!(pool.enqueue(second));
    let b = hold_worker(&pool, Some(b));
    assert_eq!(probe_scope(two), (0, true, true));
    assert_eq!(probe_scope(owner), (1, false, false));
    let b = hold_worker(&pool, Some(b));
    assert_eq!(probe_scope(owner), (1, true, false));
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
    assert!(matches!(read(), Value::Int(3)));
    assert!(matches!(read(), Value::Int(-57)));
    assert!(matches!(read(), Value::Void));
    let a = hold_worker(&pool, Some(release));
    assert_eq!(probe_scope(owner), (0, true, true));
    assert_eq!(probe_resume(owner), (0, false, true));
    assert_eq!(probe_task_registry(pool.identity()), (0, 3, 0, 0));
    assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
    assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
    assert!(pool.rx.lock().unwrap().try_recv().is_err());
    a.send(()).unwrap();
    b.send(()).unwrap();
    drop(root);
    close_pool(pool);
}
