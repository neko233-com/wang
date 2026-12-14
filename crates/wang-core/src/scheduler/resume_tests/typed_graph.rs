//! Exercise the checked workers, not their blocking CLI gate drivers.
//! A single pool worker executes each actual wake. A FIFO barrier holds
//! the next wake for inspection; it never manufactures a delivery.
use super::*;
use crate::builtins::{probe_task_registry, task_mark_failed, ResumeJoin, TaskOutcome};

mod owned;
mod pipeline;
mod serial;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    Complete,
    FaultAt(usize),
    CancelWaiting(usize),
    CancelWaitingSlot(usize),
    CancelQueued(usize),
    FaultOnIteration(i64),
    CancelOnIteration(i64),
    CancelAfterStore(i64),
}

enum Spill {
    Bool(bool),
    Int(i64),
    Float(f64),
    Induction,
    // Incoming sums for successive iterations and, on success, convergence.
    WrittenU8(&'static [u64]),
    WrittenI32(&'static [i64]),
    Retained,
}

struct Route<'a> {
    name: &'static str,
    owner_value: Option<i64>,
    subjects: [TaskOutcome; 4],
    // Expected PC, task slot and spill layout are independent of the checker.
    path: &'a [(usize, usize)],
    masks: &'a [i64],
    layout: &'a [Spill],
    stop: Stop,
}

fn probe(p: &Arc<CheckedProject>, route: Route<'_>) {
    let Route {
        name,
        owner_value,
        subjects,
        path,
        masks,
        layout,
        stop,
    } = route;
    let owned = owner_value.is_some();
    let key = format!("m0::{name}");
    let plan = p.continuation(&key).unwrap();
    assert!(plan
        .unit_await
        .as_ref()
        .unwrap()
        .matches(p, &p.functions[&key], plan));
    let pool = Scheduler::new(1, Arc::default());
    let mut held = hold_worker(&pool, None);
    let task_count = plan.slots.len() - usize::from(owned);
    let ids: Vec<_> = (0..task_count)
        .map(|_| create_task_state(None, None, pool.identity()).0)
        .collect();
    let value = owner_value.unwrap_or_default();
    let owner = Arc::new(Mutex::new(Shared::Int(value)));
    let captures = std::array::from_fn(|i| match ids.get(i) {
        Some(id) => Some(SendValue::from_value(&task_object(*id)).unwrap()),
        None if owned => Some(SendValue::Arc(owner.clone())),
        None => None,
    });
    let targets = std::array::from_fn(|i| {
        ids.get(i).map(|id| {
            resume_target(&task_object(*id), pool.identity(), 0, Span::default()).unwrap()
        })
    });
    let pending = targets[0].clone();
    let job = pool.admit_resume(
        p.clone(),
        p.entry,
        name.into(),
        captures,
        targets,
        None,
        pending,
        None,
        None,
    );
    let mut done = [false; 4];
    let mut live_ticket = None;
    let mut visits = 0_i64;
    for &(pc, slot) in path {
        // A repeated read of the terminal target must already be
        // queued. Otherwise exactly the next selected task has one waiter.
        assert_eq!(pool.workers.load(Ordering::SeqCst), 1);
        assert_eq!(pool.state.pending.load(Ordering::SeqCst), 1);
        assert_eq!(pool.resumable.load(Ordering::SeqCst), 1);
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(
                probe_resume(*id).0,
                usize::from(i == slot && !done[slot]),
                "PC{pc} target {i}"
            );
        }
        let mask = masks[pc - 1];
        let retained = layout
            .iter()
            .enumerate()
            .filter(|(i, item)| mask & (1 << *i) != 0 && matches!(item, Spill::Retained))
            .count();
        let strong = 1 + usize::from(owned) + retained;
        assert_eq!(
            Arc::strong_count(&owner),
            strong,
            "PC{pc}: arm-local Arc escaped"
        );
        if !done[slot] {
            assert!(pool.rx.lock().unwrap().try_recv().is_err());
            if stop == Stop::CancelWaiting(pc) || stop == Stop::CancelWaitingSlot(slot) {
                assert!(cancel_resume_probe(job));
                break;
            }
            match subjects[slot] {
                TaskOutcome::Completed => {}
                TaskOutcome::Cancelled => assert!(cancel_resume_probe(ids[slot])),
                TaskOutcome::Failed => task_mark_failed(ids[slot]),
            }
            task_finish(ids[slot]);
            done[slot] = true;
        }
        let mut work = pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
        let Work::Resumed(frame, ResumeDelivery::Ready(ResumeJoin::Terminal(outcome))) = &mut work
        else {
            panic!("missing terminal Unit delivery")
        };
        assert!(pool.rx.lock().unwrap().try_recv().is_err());
        assert_eq!(frame.id, job);
        assert_eq!(frame.pc.number(), pc);
        if plan.slots.len() == 3 {
            assert!(frame.captures[3].is_none() && frame.targets[3].is_none());
        }
        assert_eq!(*outcome, subjects[slot]);
        let site = plan.site(frame.pc).unwrap();
        if site.alternate_task.is_some() {
            assert_eq!(
                plan.select_task_slot(frame.pc, frame.repeat_budget),
                Some(slot)
            );
        } else {
            assert_eq!(site.task_slot, slot);
        }
        assert_eq!(plan.unit_site(frame.pc).unwrap().await_id, site.await_id);
        assert_eq!(site.incoming_mask, mask);
        let iteration = if let Some(control) = &plan.counted_loop {
            // The registration is per wake, but the frame owns just one
            // pending ticket. Neither entry nor the forward exit spends
            // budget: only successive deliveries of the same PC do.
            let ticket = std::ptr::from_ref(&frame.ticket);
            assert_eq!(*live_ticket.get_or_insert(ticket), ticket);
            assert!(frame.ticket.1 && Arc::ptr_eq(&frame.ticket.0, &pool));
            let repeated = matches!(site.edge, crate::ir::ResumeEdge::Repeat { .. });
            visits += i64::from(repeated);
            let index = (visits - 1).max(0);
            assert!(index < control.trips);
            assert_eq!(frame.repeat_budget, control.trips - 1 - index);
            repeated.then_some(index)
        } else {
            None
        };
        assert!(matches!(&frame.captures[slot],Some(SendValue::Handle {id,..}) if *id==ids[slot]));
        let actual =
            resume_target(&task_object(ids[slot]), pool.identity(), 0, Span::default()).unwrap();
        assert!(Arc::ptr_eq(frame.targets[slot].as_ref().unwrap(), &actual));
        for (i, spill) in frame.spills.iter().enumerate() {
            if mask & (1 << i) == 0 {
                assert!(spill.is_none());
                continue;
            }
            assert!(
                match (&layout[i], spill) {
                    (Spill::Retained, Some(SendValue::Arc(held))) => Arc::ptr_eq(held, &owner),
                    (Spill::Int(want), Some(SendValue::Int(n))) => n == want,
                    (Spill::Induction, Some(SendValue::Int(n))) => iteration == Some(*n),
                    (Spill::WrittenU8(values), Some(SendValue::UInt(n))) =>
                        values.get(iteration.unwrap_or(visits) as usize) == Some(n),
                    (Spill::WrittenI32(values), Some(SendValue::Int(n))) =>
                        values.get(iteration.unwrap_or(visits) as usize) == Some(n),
                    (Spill::Float(want), Some(SendValue::Float(n))) => n == want,
                    (Spill::Bool(want), Some(SendValue::Bool(v))) => v == want,
                    _ => false,
                },
                "stale or non-projectable spill {i} at PC{pc}"
            );
        }
        if iteration.is_some_and(|i| stop == Stop::CancelAfterStore(i)) {
            // Run the real Store and drop iteration locals, then cancel
            // before the worker may re-register either the repeat or exit.
            let (signal, arrived) = mpsc::channel();
            let (release, proceed) = mpsc::channel();
            frame.after_step = Some((pc, signal, proceed));
            assert!(pool.enqueue(work));
            held.send(()).unwrap();
            arrived.recv_timeout(TIMEOUT).unwrap();
            assert_eq!(Arc::strong_count(&owner), strong);
            assert_eq!(pool.state.pending.load(Ordering::SeqCst), 1);
            assert_eq!(pool.resumable.load(Ordering::SeqCst), 1);
            assert!(ids.iter().all(|id| probe_resume(*id).0 == 0));
            assert!(cancel_resume_probe(job));
            held = hold_worker(&pool, Some(release));
            break;
        }
        let cancel = stop == Stop::CancelQueued(pc)
            || iteration.is_some_and(|i| stop == Stop::CancelOnIteration(i));
        let fault = stop == Stop::FaultAt(pc)
            || iteration.is_some_and(|i| stop == Stop::FaultOnIteration(i));
        if cancel {
            assert!(cancel_resume_probe(job));
        }
        assert!(pool.enqueue(work));
        held = hold_worker(&pool, Some(held));
        if fault || cancel {
            break;
        }
    }

    let cancelled = matches!(
        stop,
        Stop::CancelWaiting(_)
            | Stop::CancelWaitingSlot(_)
            | Stop::CancelQueued(_)
            | Stop::CancelOnIteration(_)
            | Stop::CancelAfterStore(_)
    );
    let failed = matches!(stop, Stop::FaultAt(_) | Stop::FaultOnIteration(_));
    assert_eq!(probe_resume(job), (0, cancelled, failed));
    assert_eq!(probe_scope(job), (0, true, true));
    assert_eq!(Arc::strong_count(&owner), 1);
    assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
    assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(
            probe_resume(*id),
            (
                0,
                done[i] && subjects[i] == TaskOutcome::Cancelled,
                done[i] && subjects[i] == TaskOutcome::Failed
            )
        );
        assert_eq!(probe_scope(*id).2, done[i]);
        if !done[i] {
            task_finish(*id);
        }
    }
    assert_eq!(
        probe_task_registry(pool.identity()),
        (0, ids.len() + 1, 0, 0)
    );
    assert!(pool.rx.lock().unwrap().try_recv().is_err());
    held.send(()).unwrap();
    close_pool(pool);
}

fn close_pool(pool: Arc<Scheduler>) {
    // Closing this private pool must also release its sole worker's queue.
    let queue = Arc::downgrade(&pool.rx);
    drop(pool);
    let deadline = Instant::now() + TIMEOUT;
    while queue.strong_count() != 0 {
        assert!(
            Instant::now() < deadline,
            "private worker did not release its queue"
        );
        std::thread::yield_now();
    }
}

fn checked(text: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap()
}

fn check(p: &Arc<CheckedProject>, owner_value: Option<i64>, first: TaskOutcome, stop: Stop) {
    use Spill::{Bool, Int, Retained};
    let owned = owner_value.is_some();
    let value = owner_value.unwrap_or_default();
    let left = first == TaskOutcome::Completed;
    let selected = if left { 1 } else { 2 };
    let other = 3 - selected;
    let mut path = vec![
        (1, 0),
        (1 + selected, selected),
        (4, 0),
        (4 + other, other),
        (7, if owned { 0 } else { 3 }),
    ];
    if owned {
        path.push((8, 0));
    }

    let chain = [
        Bool(left),
        Retained,
        Int(value),
        Bool(left),
        Retained,
        Int(value * 2),
        Bool(left),
    ];
    let scalar = [Bool(left), Bool(left)];
    let mut subjects = [TaskOutcome::Completed; 4];
    subjects[0] = first;
    probe(
        p,
        Route {
            name: if owned { "chain" } else { "graph" },
            owner_value,
            subjects,
            path: &path,
            masks: if owned {
                &[0, 7, 7, 7, 63, 63, 63, 127]
            } else {
                &[0, 1, 1, 1, 3, 3, 3]
            },
            layout: if owned { &chain } else { &scalar },
            stop,
        },
    );
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_rearms_only_the_chosen_task_and_releases_both_owners() {
    let chain = checked(include_str!(
        "../../../tests/support/typed_unit_graph.wang.txt"
    ));
    let graph = checked(include_str!(
        "../../../tests/support/typed_unit_graph_workers.wang.txt"
    ));
    for first in [
        TaskOutcome::Completed,
        TaskOutcome::Cancelled,
        TaskOutcome::Failed,
    ] {
        check(&graph, None, first, Stop::Complete);
        check(&chain, Some(41), first, Stop::Complete);
    }
    check(&chain, Some(-7), TaskOutcome::Completed, Stop::FaultAt(4));
    for first in [TaskOutcome::Completed, TaskOutcome::Cancelled] {
        check(
            &chain,
            Some(64),
            first,
            Stop::CancelWaiting(if first == TaskOutcome::Completed {
                6
            } else {
                5
            }),
        );
        check(&chain, Some(64), first, Stop::CancelQueued(7));
    }
}

fn nested(
    p: &Arc<CheckedProject>,
    owner_value: Option<i64>,
    first: TaskOutcome,
    middle: TaskOutcome,
    stop: Stop,
) {
    use Spill::{Bool, Float, Int, Retained};
    use TaskOutcome::Completed;
    let owned = owner_value.is_some();
    let a = first == Completed;
    let b = middle == Completed;
    let value = owner_value.unwrap_or_default();
    let mut path = vec![(1, 0)];
    if a {
        path.push((2, 1));
        // PC4 repeats first. PC5 repeats other only on the PC3 route;
        // the four-Task fixture waits on a separate merge target instead.
        path.push(if b { (3, 2) } else { (4, 0) });
        path.push((5, if owned { 2 } else { 3 }));
    } else {
        path.push((6, 2));
    }
    path.push((7, 0));
    if owned {
        path.push((8, 0));
    }

    let retained = [
        Bool(a),
        Retained,
        Int(value),
        Bool(b),
        Int(value + 100),
        Float(1.5),
        Bool(a),
    ];
    let scalar = [Bool(a), Bool(b), Int(23)];
    probe(
        p,
        Route {
            name: "nested",
            owner_value,
            subjects: [first, middle, Completed, Completed],
            path: &path,
            // Bits 3..5 are dead by PC7. PC8 must keep the gap and the
            // original held pointer, not move joined to the first free slot.
            masks: if owned {
                &[0, 7, 63, 63, 63, 7, 7, 71]
            } else {
                &[0, 1, 7, 7, 7, 1, 1]
            },
            layout: if owned { &retained } else { &scalar },
            stop,
        },
    );
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_nested_keeps_shadowed_values_and_retires_only_inner_scalars() {
    use Stop::{CancelQueued, CancelWaiting, Complete, FaultAt};
    use TaskOutcome::{Cancelled, Completed, Failed};
    let owned = checked(include_str!(
        "../../../tests/support/typed_unit_nested_graph.wang.txt"
    ));
    let tasks = checked(include_str!(
        "../../../tests/support/typed_unit_nested_workers.wang.txt"
    ));
    let plan = owned.continuation("m0::nested").unwrap();
    let outer = &plan.spills[2];
    let inner = &plan.spills[4];
    assert_eq!(outer.binding, inner.binding);
    assert_eq!((outer.region.depth(), inner.region.depth()), (0, 1));
    assert_eq!(plan.sites[4].outgoing_mask, 7);
    assert_eq!(plan.sites[6].new_spill_mask, 1 << 6);
    assert_eq!(
        tasks.continuation("m0::nested").unwrap().sites[4].outgoing_mask,
        1
    );

    nested(&owned, Some(5), Completed, Completed, Complete);
    nested(&tasks, None, Completed, Completed, Complete);
    for negative in [Cancelled, Failed] {
        nested(&owned, Some(7), Completed, negative, Complete);
        nested(&owned, Some(11), negative, Completed, Complete);
        // Unlike the owner fixture both alternate worker arms trap.
        nested(&tasks, None, Completed, negative, FaultAt(4));
        nested(&tasks, None, negative, Completed, FaultAt(6));
    }
    nested(&owned, Some(-5), Completed, Completed, FaultAt(2));
    nested(&owned, Some(-7), Completed, Completed, FaultAt(3));

    // A real inner wait, a pending merge after repeating first, and
    // cancellation after lexical retirement but before the queued tail.
    nested(&owned, Some(5), Completed, Completed, CancelWaiting(3));
    nested(&owned, Some(7), Completed, Cancelled, CancelWaiting(5));
    nested(&tasks, None, Completed, Completed, CancelWaiting(5));
    nested(&owned, Some(5), Completed, Completed, CancelQueued(7));
}

fn counted(p: &Arc<CheckedProject>, value: i64, step: TaskOutcome, iterations: usize, stop: Stop) {
    use Spill::{Bool, Induction, Int, Retained};
    use TaskOutcome::Completed;
    let guarded = p.functions.contains_key("m0::work");
    let name = if guarded { "work" } else { "counted" };
    let plan = p.continuation(&format!("m0::{name}")).unwrap();
    let control = plan.counted_loop.as_ref().unwrap();
    let trips = if guarded { 4 } else { 8 };
    assert_eq!(control.trips, trips);
    assert_eq!(control.break_at, guarded.then_some(3));
    assert_eq!(control.slot, 0);
    assert_eq!(plan.sites.len(), 3);
    assert_eq!(plan.packed_edges(), 0x602);
    assert_eq!(plan.packed_targets(), 0x70024 | (trips << 20));
    assert_eq!(plan.spills.len(), 4);
    assert_eq!(plan.spills[0].binding, plan.spills[3].binding);
    assert_eq!(plan.spills[0].region.depth(), 1);
    assert_eq!(plan.spills[3].region.depth(), 0);
    let repeat = &plan.sites[1];
    assert_eq!(repeat.outgoing_mask, 14);
    assert_eq!(repeat.new_spill_mask | repeat.writeback_mask, 0);

    // Only the first visit can finish the step subject. Later visits
    // must each be queued exactly once without adding a second waiter.
    let mut path = vec![(1, 0)];
    path.extend((0..iterations).map(|_| (2, 1)));
    path.push((3, 2));
    probe(
        p,
        Route {
            name,
            owner_value: Some(value),
            subjects: [Completed, step, Completed, Completed],
            path: &path,
            masks: &[0, 15, 14],
            layout: &[Induction, Bool(true), Retained, Int(value)],
            stop,
        },
    );
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_counted_spends_only_backedges_and_breaks_without_replay() {
    use Stop::{CancelOnIteration, CancelWaiting, Complete, FaultOnIteration};
    use TaskOutcome::{Cancelled, Completed, Failed};
    let full = checked(include_str!(
        "../../../tests/support/typed_unit_counted_loop.wang.txt"
    ));
    let guard = checked(include_str!(
        "../../../tests/support/typed_unit_guarded_break.wang.txt"
    ));

    counted(&full, 41, Completed, 8, Complete);
    counted(&guard, 0, Completed, 1, Complete);
    counted(&guard, 2, Completed, 3, Complete);
    counted(&guard, 8, Completed, 4, Complete);
    for step in [Cancelled, Failed] {
        // A negative observation traps in observe, but is an early exit in
        // should_break. Only the latter may register on last.
        counted(&full, 41, step, 1, FaultOnIteration(0));
        counted(&guard, 6, step, 1, Complete);
    }
    counted(&full, -7, Completed, 3, FaultOnIteration(2));
    counted(&guard, -9, Completed, 2, FaultOnIteration(1));
    counted(&full, 41, Completed, 8, CancelWaiting(2));
    counted(&full, 41, Completed, 8, CancelOnIteration(7));
    counted(&guard, 2, Completed, 3, CancelOnIteration(2));
    counted(&guard, 0, Completed, 1, CancelWaiting(3));
}

// The queued probe below observes failure and absence of a subsequent
// delivery. Separately step a checked worker in a private BufferHost so
// its last committed frame is inspectable even on the error return.
fn check_uncommitted_division(p: &Arc<CheckedProject>) {
    let pool = Scheduler::new(1, Arc::default());
    let ids: [i64; 3] = std::array::from_fn(|_| create_task_state(None, None, pool.identity()).0);
    task_finish(ids[0]);
    task_finish(ids[1]);
    let (job, cancel) = create_task_state(None, None, pool.identity());
    let owner = Arc::new(Mutex::new(Shared::Int(-1)));
    let captures = std::array::from_fn(|i| {
        Some(match ids.get(i) {
            Some(id) => SendValue::from_value(&task_object(*id)).unwrap(),
            None => SendValue::Arc(owner.clone()),
        })
    });
    let mut spills = std::array::from_fn(|_| None);
    let mut vm = Vm::new(crate::BufferHost::new());
    vm.attach_scheduler(pool.clone());
    vm.mark_worker();
    vm.enter_task(Some(job), cancel);
    vm.set_fallible_task(true);
    vm.load_resume_project(p.clone());
    let plan = p.continuation("m0::tally").unwrap();
    let ready = ResumeJoin::Terminal(TaskOutcome::Completed);
    for (pc, expected) in [(plan.sites[0].pc, 250), (plan.sites[1].pc, 4)] {
        let next = vm
            .run_resume_step(p.entry, "tally", pc, ready, &captures, &mut spills)
            .unwrap();
        assert_eq!(next, Some(plan.sites[1].pc));
        assert!(matches!(spills[3], Some(SendValue::UInt(n)) if n == expected));
    }
    let error = vm
        .run_resume_step(
            p.entry,
            "tally",
            plan.sites[1].pc,
            ready,
            &captures,
            &mut spills,
        )
        .unwrap_err();
    assert_eq!(error.len(), 1);
    assert_eq!(error[0].code.as_deref(), Some("E_TASK_PANIC"));
    assert_eq!(vm.host().take_err(), "wang: task panic: division by zero\n");
    assert_eq!(vm.host().take_out(), "0\n4\n");
    assert!(matches!(spills[0], Some(SendValue::Int(1))));
    assert!(matches!(spills[3], Some(SendValue::UInt(4))));
    assert!(matches!(&spills[2],Some(SendValue::Arc(held)) if Arc::ptr_eq(held,&owner)));
    assert_eq!(Arc::strong_count(&owner), 3);
    drop(spills);
    drop(captures);
    assert_eq!(Arc::strong_count(&owner), 1);
    task_finish(job);
    assert_eq!(probe_resume(job), (0, false, true));
    assert!(!probe_scope(ids[2]).2);
    task_finish(ids[2]);
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_writes_only_committed_sums_at_repeat_and_guard_exit() {
    use crate::types::{IntTy, Type, UIntTy};
    use Spill::{Bool, Induction, Retained, WrittenI32, WrittenU8};
    use Stop::{CancelAfterStore, Complete, FaultOnIteration};
    use TaskOutcome::{Cancelled, Completed, Failed};
    let tally = checked(include_str!(
        "../../../tests/support/typed_unit_accumulator.wang.txt"
    ));
    let workers = checked(include_str!(
        "../../../tests/support/typed_unit_loop_workers.wang.txt"
    ));
    for (p, key, trips, ordinal, slot, ty) in [
        (&tally, "m0::tally", 4, 7, 3, Type::UInt(UIntTy::U8)),
        (&workers, "m0::counted", 3, 5, 2, Type::Int(IntTy::I32)),
    ] {
        let plan = p.continuation(key).unwrap();
        let counter = plan.counted_loop.as_ref().unwrap();
        assert_eq!((counter.trips, counter.break_at), (trips, Some(ordinal)));
        assert_eq!(plan.slots.len(), slot + 1);
        assert_eq!(plan.spills.len(), slot + 1);
        assert_eq!(plan.spills.iter().filter(|s| s.mutable).count(), 1);
        assert!(plan.spills[slot].mutable);
        assert_eq!(plan.spills[slot].ty, ty);
        assert_eq!(plan.sites[1].writeback_mask, 1 << slot);
        assert_eq!(plan.sites[1].new_spill_mask, 0);
        assert_eq!(plan.sites[1].outgoing_mask, (2 << slot) - 2);
    }

    let run = |limit, step, values: &'static [u64], stop| {
        let mut path = vec![(1, 0)];
        let iterations = values.len() - usize::from(stop == Complete);
        path.extend((0..iterations).map(|_| (2, 1)));
        if stop == Complete {
            path.push((3, 2));
        }
        probe(
            &tally,
            Route {
                name: "tally",
                owner_value: Some(limit),
                subjects: [Completed, step, Completed, Completed],
                path: &path,
                masks: &[0, 15, 14],
                layout: &[Induction, Bool(true), Retained, WrittenU8(values)],
                stop,
            },
        );
    };
    // Break before the suffix exposes the wrapped 254+2 result itself.
    run(0, Completed, &[250, 0], Complete);
    run(1, Completed, &[250, 4, 10], Complete);
    run(9, Completed, &[250, 4, 14, 24, 34], Complete);
    run(-1, Completed, &[250, 4], FaultOnIteration(1));
    run(9, Completed, &[250], CancelAfterStore(0));
    run(1, Completed, &[250, 4], CancelAfterStore(1));
    for step in [Failed, Cancelled] {
        run(1, step, &[250], FaultOnIteration(0));
    }
    check_uncommitted_division(&tally);
    for stop in [Complete, CancelAfterStore(0), CancelAfterStore(1)] {
        probe(
            &workers,
            Route {
                name: "counted",
                owner_value: None,
                subjects: [Completed; 4],
                path: &[(1, 0), (2, 1), (2, 1), (3, 2)],
                masks: &[0, 7, 6],
                layout: &[Induction, Bool(true), WrittenI32(&[0, 1, 3])],
                stop,
            },
        );
    }
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_alternates_one_ticket_between_distinct_subjects() {
    use Spill::{Bool, Induction, WrittenI32};
    use Stop::{
        CancelAfterStore, CancelOnIteration, CancelWaiting, CancelWaitingSlot, Complete, FaultAt,
    };
    use TaskOutcome::{Cancelled, Completed, Failed};
    let p = checked(include_str!(
        "../../../tests/support/typed_unit_alternating_workers.wang.txt"
    ));
    let plan = p.continuation("m0::alternate").unwrap();
    assert_eq!(plan.sites.len(), 3);
    assert_eq!(plan.packed_edges(), 0x602);
    assert_eq!(plan.packed_targets(), 0x224f0034);
    let repeat = &plan.sites[1];
    let other = repeat.alternate_task.unwrap();
    assert_eq!(
        (repeat.task_slot, other.slot, other.iterations),
        (1, 2, 0b1010)
    );
    assert_eq!(repeat.writeback_mask, 4);
    assert_eq!(plan.select_task_slot(repeat.pc, -1), None);
    assert_eq!(plan.select_task_slot(repeat.pc, 4), None);

    // The first two visits arm independent targets. The next two re-use
    // their respective terminal results; last must not arm before both.
    for (left, last, stop) in [
        (Cancelled, Completed, Complete),
        (Failed, Completed, Complete),
        (Cancelled, Completed, CancelWaitingSlot(1)),
        (Cancelled, Completed, CancelWaitingSlot(2)),
        (Cancelled, Completed, CancelAfterStore(0)),
        (Cancelled, Completed, CancelAfterStore(1)),
        (Cancelled, Completed, CancelOnIteration(2)),
        (Cancelled, Completed, CancelOnIteration(3)),
        (Cancelled, Completed, CancelAfterStore(3)),
        (Cancelled, Completed, CancelWaiting(3)),
        (Cancelled, Failed, FaultAt(3)),
    ] {
        probe(
            &p,
            Route {
                name: "alternate",
                owner_value: None,
                subjects: [Completed, left, Completed, last],
                path: &[(1, 0), (2, 1), (2, 2), (2, 1), (2, 2), (3, 3)],
                masks: &[0, 7, 6],
                layout: &[Induction, Bool(true), WrittenI32(&[0, -10, 1, -11, 2])],
                stop,
            },
        );
    }
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_scheduled_uses_the_second_target_twice_before_switching() {
    use Spill::{Bool, Induction, WrittenI32};
    use Stop::{CancelAfterStore, CancelOnIteration, CancelWaitingSlot, Complete};
    use TaskOutcome::{Cancelled, Completed, Failed};
    let p = checked(include_str!(
        "../../../tests/support/typed_unit_scheduled_workers.wang.txt"
    ));
    let plan = p.continuation("m0::scheduled").unwrap();
    assert_eq!(plan.sites.len(), 3);
    assert_eq!(plan.packed_edges(), 0x602);
    assert_eq!(plan.packed_targets(), 0xe24f0034);
    assert_eq!(plan.sites[1].alternate_task.unwrap().iterations, 3);
    assert_eq!(plan.sites[1].writeback_mask, 4);
    for (right, stop) in [
        (Cancelled, Complete),
        (Failed, Complete),
        (Cancelled, CancelWaitingSlot(2)),
        (Cancelled, CancelOnIteration(1)),
        (Cancelled, CancelAfterStore(1)),
        (Cancelled, CancelWaitingSlot(1)),
        (Cancelled, CancelOnIteration(3)),
        (Cancelled, CancelAfterStore(3)),
    ] {
        probe(
            &p,
            Route {
                name: "scheduled",
                owner_value: None,
                subjects: [Completed, Completed, right, Completed],
                path: &[(1, 0), (2, 2), (2, 2), (2, 1), (2, 1), (3, 3)],
                masks: &[0, 7, 6],
                layout: &[Induction, Bool(true), WrittenI32(&[0, -10, -21, -9, 4])],
                stop,
            },
        );
    }
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_scheduled_discards_only_the_observer_not_its_parent_link() {
    use crate::ir::MAX_RESUMABLE_TASKS;
    use crate::value::Value;
    let source = include_str!("../../../tests/support/typed_unit_scheduled_workers.wang.txt");
    let p = checked(source);
    let other = checked(source); // identical expression IDs, different checked generation
    for mode in [
        "callback", "project", "captures", "flag", "early", "capacity", "queued", "parked",
    ] {
        let pool = Scheduler::new(1, Arc::default());
        let mut barrier = hold_worker(&pool, None);
        let mut vm = Vm::new(crate::host::BufferHost::new());
        vm.attach_scheduler(pool.clone());
        vm.load(p.clone(), false).unwrap();
        let tasks: [_; 4] = std::array::from_fn(|_| create_task_state(None, None, pool.identity()));
        let ids = tasks.each_ref().map(|t| t.0);
        let [first, left, held, last] = ids;
        for id in [first, left, last] {
            task_finish(id);
        }
        let args = || ids.map(task_object).to_vec();
        assert!(vm
            .call_function(p.entry, "parent", args(), Span::default())
            .is_err());
        assert!(vm
            .launch_task(
                p.entry,
                Value::fn_ref(p.entry, "parent"),
                args(),
                None,
                false,
                false,
                Span::default()
            )
            .is_err());
        assert!(vm
            .probe_scheduled_launch([first, left, left, last])
            .is_err());
        let foreign = create_task_state(None, None, 0).0;
        assert!(vm
            .probe_scheduled_launch([first, left, foreign, last])
            .is_err());
        task_finish(foreign);
        assert_eq!(probe_task_registry(pool.identity()), (1, 3, 0, 0));

        // The real checked main launch is intercepted only after submission.
        let parent = vm.probe_scheduled_launch(ids).unwrap();
        drop(vm);
        let mut work = pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
        let Work::Ordinary(job) = &mut work else {
            panic!("missing scheduled callback")
        };
        assert!(matches!(
            job.scope.as_ref(),
            Some(crate::interp::JobPermit::Scheduled(_))
        ));
        assert_eq!(job.task_id, Some(parent));
        match mode {
            "callback" => job.name = "must".into(),
            "project" => job.program = other.clone(),
            "captures" => job.args.swap(1, 2),
            "flag" => job.cancel = Some(tasks[2].1.clone()),
            "early" => assert!(cancel_resume_probe(parent)),
            "capacity" => pool.resumable.store(MAX_RESUMABLE_TASKS, Ordering::SeqCst),
            _ => {}
        }
        assert!(pool.enqueue(work));
        barrier = hold_worker(&pool, Some(barrier));
        let admitted = matches!(mode, "queued" | "parked");
        if admitted {
            // Parent has returned. It cannot publish until this exact
            // descendant has released its ticket, even with no observer.
            assert_eq!(probe_scope(parent), (1, true, false));
            assert_eq!(probe_task_registry(pool.identity()), (3, 3, 1, 0));
            let wake = pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
            let Work::Resumed(
                frame,
                ResumeDelivery::Ready(ResumeJoin::Terminal(TaskOutcome::Completed)),
            ) = &wake
            else {
                panic!("missing first wake")
            };
            let child = frame.id;
            assert_eq!(frame.pc.number(), 1);
            assert!(crate::builtins::has_active_parent(
                child,
                parent,
                Some(&frame.cancel)
            ));
            if mode == "queued" {
                assert!(cancel_resume_probe(parent));
            }
            assert!(pool.enqueue(wake));
            barrier = hold_worker(&pool, Some(barrier));
            if mode == "parked" {
                // A print is not a registration: observe the actual link
                // after PC1 returned and PC2 armed the alternate.
                assert_eq!(probe_resume(held), (1, false, false));
                assert_eq!(probe_resume(left), (0, false, false));
                assert_eq!(probe_scope(parent), (1, true, false));
                assert_eq!(pool.state.pending.load(Ordering::SeqCst), 1);
                assert_eq!(pool.resumable.load(Ordering::SeqCst), 1);
                assert!(cancel_resume_probe(parent));
            }
            assert_eq!(probe_resume(child), (0, true, false));
        }
        let cancelled = admitted || mode == "early";
        let registered = admitted || mode == "capacity";
        if mode == "capacity" {
            assert_eq!(
                pool.resumable.swap(0, Ordering::SeqCst),
                MAX_RESUMABLE_TASKS
            );
        }
        assert_eq!(probe_scope(parent), (0, true, true), "{mode}");
        assert_eq!(probe_resume(parent), (0, cancelled, !cancelled), "{mode}");
        assert_eq!(probe_resume(held), (0, false, false));
        assert_eq!(probe_scope(held), (0, false, false));
        task_finish(held);
        assert_eq!(probe_resume(held), (0, false, false));
        assert_eq!(
            probe_task_registry(pool.identity()),
            (0, 5 + usize::from(registered), 0, 0)
        );
        assert_eq!(pool.workers.load(Ordering::SeqCst), 1);
        assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
        assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
        assert!(pool.rx.lock().unwrap().try_recv().is_err());
        barrier.send(()).unwrap();
        close_pool(pool);
    }
}

fn await_timer_check(check: impl Fn() -> bool) {
    let deadline = Instant::now() + TIMEOUT;
    while !check() {
        assert!(Instant::now() < deadline, "timer or observer did not drain");
        std::thread::yield_now();
    }
}

fn close_timers(pool: Arc<Scheduler>, barrier: mpsc::Sender<()>, total: usize) {
    await_timer_check(|| pool.state.pending.load(Ordering::SeqCst) == 0);
    assert_eq!(probe_task_registry(pool.identity()), (0, total, 0, 0));
    assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
    assert_eq!(pool.workers.load(Ordering::SeqCst), 1);
    assert!(pool.rx.lock().unwrap().try_recv().is_err());
    let service = pool.timers.get().map(Arc::downgrade);
    barrier.send(()).unwrap();
    close_pool(pool);
    // A deadline ticket finishes just before the reactor leaves its
    // active section. Observe the reactor's own release as well.
    if let Some(service) = service {
        await_timer_check(|| service.strong_count() == 0);
    }
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_timer_claims_only_the_actual_external_terminal() {
    use crate::{builtins::call_builtin, value::Value};
    use TaskOutcome::{Cancelled, Completed, Failed};
    let literal = checked(include_str!(
        "../../../tests/support/typed_unit_task_after_ms.wang.txt"
    ));
    let dynamic = checked(include_str!(
        "../../../tests/support/typed_unit_task_after_ms_dynamic.wang.txt"
    ));
    for mode in [
        "ready",
        "discarded",
        "cancel before",
        "cancel after",
        "cancel observer",
        "rejected",
    ] {
        let (program, worker, outcome) = match mode {
            "ready" | "discarded" => (&literal, "m0::deadline_success", Completed),
            "rejected" => (&dynamic, "m0::observe_failure", Failed),
            _ => (&literal, "m0::deadline_cancelled", Cancelled),
        };
        let discarded = mode == "discarded";
        let pool = Scheduler::new(1, Arc::default());
        let mut barrier = hold_worker(&pool, None);
        let mut vm = Vm::new(crate::host::BufferHost::new());
        vm.attach_scheduler(pool.clone());
        vm.load(program.clone(), false).unwrap();
        let timer = vm.probe_timer_call(worker, discarded, None).unwrap();
        assert!(vm.probe_timer_call(worker, discarded, None).is_err());
        if mode == "cancel before" {
            assert!(cancel_resume_probe(timer));
            await_timer_check(|| probe_scope(timer).2);
        }
        if outcome == Completed {
            // Same worker, different producer and start. Neither origin is interchangeable.
            assert!(vm
                .probe_timer_call(worker, !discarded, Some(timer))
                .is_err());
        }
        let observer = vm.probe_timer_call(worker, discarded, Some(timer)).unwrap();
        assert_ne!(timer, observer);
        assert!(vm.probe_timer_call(worker, discarded, Some(timer)).is_err());
        assert_eq!(pool.resumable.load(Ordering::SeqCst), 1);
        if matches!(mode, "cancel after" | "cancel observer") {
            assert_eq!(probe_resume(timer), (1, false, false));
            assert_eq!(probe_scope(timer), (0, false, false));
            if mode == "cancel observer" {
                assert!(cancel_resume_probe(observer));
                assert_eq!(probe_resume(observer), (0, true, false));
                assert_eq!(probe_resume(timer), (0, false, false));
                assert!(!probe_scope(timer).2);
            }
            assert!(cancel_resume_probe(timer));
        }
        if mode != "cancel observer" {
            let wake = pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
            let Work::Resumed(frame, ResumeDelivery::Ready(ResumeJoin::Terminal(delivery))) = &wake
            else {
                panic!("missing timer delivery")
            };
            assert_eq!(
                (*delivery, frame.id, frame.pc.number()),
                (outcome, observer, 1)
            );
            assert!(matches!(&frame.captures[0],Some(SendValue::Handle{id,..}) if *id == timer));
            assert!(frame.captures[1..].iter().all(Option::is_none));
            assert!(frame.spills.iter().all(Option::is_none));
            assert!(pool.enqueue(wake));
            barrier = hold_worker(&pool, Some(barrier));
            assert_eq!(probe_resume(observer), (0, false, false));
            assert!(probe_scope(observer).2);
        }
        await_timer_check(|| probe_scope(timer).2);
        assert_eq!(
            probe_resume(timer),
            (0, outcome == Cancelled, outcome == Failed)
        );
        let mut code = |id| match call_builtin(
            &mut vm,
            "Task.DeadlineFailureCode",
            vec![task_object(id)],
            program.entry,
            Span::default(),
        )
        .unwrap()
        {
            Value::Int(code) => code,
            _ => panic!("missing deadline code"),
        };
        assert_eq!(code(timer), i64::from(outcome == Failed));
        assert_eq!(code(observer), 0);
        let total = if outcome == Failed {
            // A real range failure propagates the state, not a deadline
            // failure code, to the owning ordinary task.
            let parent = create_task_state(None, None, pool.identity()).0;
            let child = pool.produce_deadline(Some(parent), 60001, None);
            task_finish(parent);
            assert_eq!(probe_resume(parent), (0, false, true));
            assert_eq!((code(child), code(parent)), (1, 0));
            assert!(pool.timers.get().is_none());
            assert_eq!(vm.host().take_out(), "-1\n");
            4
        } else {
            2
        };
        drop(vm);
        close_timers(pool, barrier, total);
    }
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_timer_aborts_only_unclaimed_production_on_error_or_swap() {
    use crate::value::Value;
    let source = include_str!("../../../tests/support/typed_unit_task_after_ms.wang.txt");
    let p = checked(source);
    let worker = "m0::deadline_cancelled";
    for replace in [false, true] {
        let pool = Scheduler::new(1, Arc::default());
        let barrier = hold_worker(&pool, None);
        let mut vm = Vm::new(crate::host::BufferHost::new());
        vm.attach_scheduler(pool.clone());
        vm.load(p.clone(), false).unwrap();
        let unrelated = pool.produce_deadline(None, 60000, None);
        let pending = vm.probe_timer_call(worker, false, None).unwrap();
        assert!(vm.probe_timer_call(worker, false, Some(unrelated)).is_err());
        assert_eq!(probe_resume(unrelated), (0, false, false));
        assert_eq!(probe_task_registry(pool.identity()), (2, 0, 0, 0));
        if replace {
            vm.load(checked(source), false).unwrap();
        } else {
            // Exercise the normal Result error boundary, not panic unwind.
            let fault = vm
                .call_function(p.entry, "must", vec![Value::Bool(false)], Span::default())
                .unwrap_err();
            assert!(fault.message.contains("invalid deadline delivery"));
        }
        await_timer_check(|| probe_scope(pending).2);
        assert_eq!(probe_resume(pending), (0, true, false));
        assert!(vm.probe_timer_call(worker, false, Some(pending)).is_err());
        assert_eq!(probe_scope(unrelated), (0, false, false));
        assert!(cancel_resume_probe(unrelated));
        drop(vm);
        close_timers(pool, barrier, 2);
    }
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_local_deadline_signals_are_bound_to_real_activations() {
    use crate::{
        builtins::{call_builtin, handle_id, scope_handoff_available},
        value::Value,
    };
    let program = checked(include_str!(
        "../../../tests/support/typed_unit_local_deadline.wang.txt"
    ));
    for mode in ["normal", "cancel start", "cancel queued", "reject final"] {
        let pool = Scheduler::new(1, Arc::default());
        let mut barrier = hold_worker(&pool, None);
        let mut vm = Vm::new(crate::host::BufferHost::new());
        vm.attach_scheduler(pool.clone());
        vm.load(program.clone(), false).unwrap();
        let mut make = || {
            call_builtin(
                &mut vm,
                "Channel.Create",
                vec![Value::Int(1)],
                0,
                Span::default(),
            )
            .unwrap()
        };
        let channel = make();
        let other = make();
        let channel_id = handle_id(&channel, "Channel").unwrap();
        let payload = Arc::new(Mutex::new(Shared::Int(233)));
        let mut total = 0;
        for i in 0..3 {
            let run = |vm: &mut Vm<_>, index, receive| {
                vm.probe_local_deadline(index, receive, &channel, &payload)
            };
            assert!(run(&mut vm, (i + 1) % 3, false).is_err());
            if i != 0 {
                assert!(vm.probe_local_deadline(i, false, &other, &payload).is_err());
                assert!(vm
                    .probe_local_deadline(
                        i,
                        false,
                        &channel,
                        &Arc::new(Mutex::new(Shared::Int(233)))
                    )
                    .is_err());
            }
            let reject = mode == "reject final" && i == 2;
            if reject {
                assert_eq!(
                    pool.resumable
                        .swap(crate::ir::MAX_RESUMABLE_TASKS, Ordering::SeqCst),
                    0
                );
            }
            let task = run(&mut vm, i, false).unwrap();
            total += 1;
            if reject {
                assert_eq!(
                    pool.resumable.swap(0, Ordering::SeqCst),
                    crate::ir::MAX_RESUMABLE_TASKS
                );
                assert_eq!(probe_resume(task), (0, false, true));
                assert!(run(&mut vm, i, true)
                    .unwrap_err()
                    .message
                    .contains("without a signal"));
                break;
            }
            assert_eq!(Arc::strong_count(&payload), 2);
            assert!(run(&mut vm, i, false).is_err());
            assert!(run(&mut vm, i, true).is_err());
            if mode == "cancel start" {
                assert!(cancel_resume_probe(task));
            }
            barrier = hold_worker(&pool, Some(barrier));
            if mode != "cancel start" {
                total += 1;
                let wake = pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
                let Work::Resumed(frame, ResumeDelivery::Ready(ResumeJoin::Terminal(outcome))) =
                    &wake
                else {
                    panic!("missing owned timer delivery")
                };
                assert_eq!(frame.id, task);
                assert_eq!(frame.pc.number(), 1);
                assert_eq!(
                    *outcome,
                    if i == 2 {
                        TaskOutcome::Failed
                    } else {
                        TaskOutcome::Completed
                    }
                );
                assert!(frame.targets.iter().all(Option::is_none));
                assert!(frame.spills.iter().all(Option::is_none));
                assert!(
                    matches!(&frame.captures[2],Some(SendValue::Arc(owner)) if Arc::ptr_eq(owner,&payload))
                );
                assert!(pool.enqueue(wake));
                if mode == "cancel queued" {
                    assert!(cancel_resume_probe(task));
                }
                barrier = hold_worker(&pool, Some(barrier));
            }
            assert_eq!(probe_scope(task), (0, true, true));
            assert_eq!(Arc::strong_count(&payload), 1);
            if mode.starts_with("cancel") {
                assert_eq!(probe_resume(task), (0, true, false));
                assert!(run(&mut vm, i, true)
                    .unwrap_err()
                    .message
                    .contains("without a signal"));
                break;
            }
            assert_eq!(probe_resume(task), (0, false, i == 2));
            assert!(run(&mut vm, (i + 1) % 3, true).is_err());
            assert!(vm.probe_local_deadline(i, true, &other, &payload).is_err());
            assert_eq!(
                run(&mut vm, i, true).unwrap(),
                if i == 2 { -1 } else { 233 }
            );
            assert!(run(&mut vm, i, true).is_err());
        }
        assert!(vm
            .probe_local_deadline(0, false, &channel, &payload)
            .is_err());
        assert!(scope_handoff_available(channel_id));
        assert_eq!(Arc::strong_count(&payload), 1);
        drop(vm);
        close_timers(pool, barrier, total);
    }
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_scoped_deadline_owns_only_its_reported_activation() {
    use crate::{
        builtins::{call_builtin, handle_id, scope_handoff_available},
        value::Value,
    };
    let p = checked(include_str!(
        "../../../tests/support/typed_unit_local_deadline_workers.wang.txt"
    ));
    let s = p
        .async_local_deadline_for("m0::activate")
        .unwrap()
        .scope()
        .unwrap();
    for mode in [
        "cancel",
        "root error",
        "lost",
        "capacity",
        "missing grant",
        "own timer",
        "missing wake grant",
    ] {
        let pool = Scheduler::new(1, Arc::default());
        let mut barrier = hold_worker(&pool, None);
        let mut vm = Vm::new(crate::host::BufferHost::new());
        vm.attach_scheduler(pool.clone());
        vm.load(p.clone(), false).unwrap();
        assert!(vm
            .call_function(p.entry, "scene", vec![], Span::default())
            .is_err());
        let mut make = || {
            call_builtin(
                &mut vm,
                "Channel.Create",
                vec![Value::Int(1)],
                0,
                Span::default(),
            )
            .unwrap()
        };
        let report = make();
        let effects = make();
        let owner = Arc::new(Mutex::new(Shared::Int(233)));
        let run = |vm: &mut Vm<_>, site| vm.probe_deadline_scope(site, &owner, &effects, &report);
        let other = pool.produce_deadline(None, 60000, None);
        let service = run(&mut vm, s.service()).unwrap();
        let parent = run(&mut vm, s.launch()).unwrap();
        if mode == "lost" {
            assert!(cancel_resume_probe(parent));
        }
        if mode == "capacity" {
            assert_eq!(
                pool.resumable
                    .swap(crate::ir::MAX_RESUMABLE_TASKS, Ordering::SeqCst),
                0
            );
        }
        barrier = hold_worker(&pool, Some(barrier));
        let mut total = 3;
        if mode == "lost" {
            assert_eq!(probe_resume(parent), (0, true, false));
            assert!(run(&mut vm, s.receive()).is_err());
            await_timer_check(|| probe_scope(service).2);
            assert_eq!(probe_resume(service), (0, true, false));
        } else {
            let child = run(&mut vm, s.receive()).unwrap();
            total += 1;
            assert_ne!(parent, child);
            assert_ne!(child, service);
            if mode == "capacity" {
                assert_eq!(
                    pool.resumable.swap(0, Ordering::SeqCst),
                    crate::ir::MAX_RESUMABLE_TASKS
                );
                assert_eq!(probe_resume(child), (0, false, true));
                assert_eq!(probe_resume(parent), (0, false, true));
            } else {
                assert_eq!(probe_scope(parent), (1, true, false));
                let mut start = pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
                let Work::Resumed(frame, ResumeDelivery::Start) = &mut start else {
                    panic!("expected PC0")
                };
                assert_eq!(frame.id, child);
                assert!(matches!(
                    frame.permit,
                    Some(crate::interp::ResumePermit::Deadline(_))
                ));
                let (send, timer) = mpsc::channel();
                frame.after_owned_deadline = Some(send);
                if mode == "missing grant" {
                    drop(frame.permit.take());
                }
                assert!(pool.enqueue(start));
                barrier = hold_worker(&pool, Some(barrier));
                if mode == "missing grant" {
                    assert_eq!(probe_resume(child), (0, false, true));
                    assert_eq!(probe_resume(parent), (0, false, true));
                } else {
                    total += 1;
                    let owned = timer.recv_timeout(TIMEOUT).unwrap();
                    assert_ne!(owned, service);
                    assert_ne!(owned, other);
                    assert_eq!(probe_resume(owned), (1, false, false));
                    assert_eq!(probe_scope(child), (1, false, false));
                    assert_eq!(probe_task_registry(pool.identity()), (5, 0, 2, 0));
                    assert_eq!(vm.probe_deadline_links(), 2);
                    if matches!(mode, "own timer" | "missing wake grant") {
                        // The actual descendant's cancellation, not an injected
                        // wake, delivers the nominal Cancelled arm at PC1.
                        assert!(cancel_resume_probe(owned));
                        let mut wake = pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
                        let Work::Resumed(
                            frame,
                            ResumeDelivery::Ready(ResumeJoin::Terminal(TaskOutcome::Cancelled)),
                        ) = &mut wake
                        else {
                            panic!("missing PC1 cancellation")
                        };
                        assert_eq!(frame.id, child);
                        assert!(matches!(
                            frame.permit,
                            Some(crate::interp::ResumePermit::Deadline(_))
                        ));
                        if mode == "missing wake grant" {
                            drop(frame.permit.take());
                        }
                        assert!(pool.enqueue(wake));
                        barrier = hold_worker(&pool, Some(barrier));
                    } else if mode == "root error" {
                        let err = run(&mut vm, s.receive()).unwrap_err();
                        assert!(err.message.contains("invalid checked deadline handoff"));
                        await_timer_check(|| probe_scope(service).2);
                        assert_eq!(probe_resume(service), (0, true, false));
                    } else {
                        assert!(cancel_resume_probe(parent));
                    }
                    await_timer_check(|| probe_scope(parent).2);
                    assert_eq!(probe_resume(owned), (0, true, false));
                    let rejected = mode == "missing wake grant";
                    assert_eq!(probe_resume(child), (0, !rejected, rejected));
                    assert_eq!(probe_resume(parent), (0, !rejected, rejected));
                }
            }
            if mode != "root error" {
                assert_eq!(vm.probe_deadline_links(), 1);
                assert!(
                    !probe_scope(service).2,
                    "scope touched the independent timer"
                );
                assert!(cancel_resume_probe(service));
            }
            assert!(scope_handoff_available(
                handle_id(&report, "Channel").unwrap()
            ));
        }
        assert_eq!(Arc::strong_count(&owner), 1);
        assert!(scope_handoff_available(
            handle_id(&effects, "Channel").unwrap()
        ));
        assert!(!probe_scope(other).2);
        assert!(cancel_resume_probe(other));
        drop(vm);
        close_timers(pool, barrier, total);
    }
}
