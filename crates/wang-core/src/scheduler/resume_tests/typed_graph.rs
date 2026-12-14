//! Exercise the checked workers, not their blocking CLI gate drivers.
//! A single pool worker executes each actual wake. A FIFO barrier holds
//! the next wake for inspection; it never manufactures a delivery.
use super::*;
use crate::builtins::{probe_task_registry, task_mark_failed, ResumeJoin, TaskOutcome};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    Complete,
    FaultAt(usize),
    CancelWaiting(usize),
    CancelQueued(usize),
    FaultOnIteration(i64),
    CancelOnIteration(i64),
}

enum Spill {
    Bool(bool),
    Int(i64),
    Float(f64),
    Induction,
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
    let ids: Vec<_> = (0..if owned { 3 } else { 4 })
        .map(|_| create_task_state(None, None, pool.identity()).0)
        .collect();
    let value = owner_value.unwrap_or_default();
    let owner = Arc::new(Mutex::new(Shared::Int(value)));
    let captures = std::array::from_fn(|i| {
        Some(match ids.get(i) {
            Some(id) => SendValue::from_value(&task_object(*id)).unwrap(),
            None => SendValue::Arc(owner.clone()),
        })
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
            if stop == Stop::CancelWaiting(pc) {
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
        let work = pool.rx.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
        let Work::Resumed(frame, ResumeDelivery::Ready(ResumeJoin::Terminal(outcome))) = &work
        else {
            panic!("missing terminal Unit delivery")
        };
        assert!(pool.rx.lock().unwrap().try_recv().is_err());
        assert_eq!(frame.id, job);
        assert_eq!(frame.pc.number(), pc);
        assert_eq!(*outcome, subjects[slot]);
        let site = plan.site(frame.pc).unwrap();
        assert_eq!(site.task_slot, slot);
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
                    (Spill::Float(want), Some(SendValue::Float(n))) => n == want,
                    (Spill::Bool(want), Some(SendValue::Bool(v))) => v == want,
                    _ => false,
                },
                "stale or non-projectable spill {i} at PC{pc}"
            );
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
        Stop::CancelWaiting(_) | Stop::CancelQueued(_) | Stop::CancelOnIteration(_)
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
