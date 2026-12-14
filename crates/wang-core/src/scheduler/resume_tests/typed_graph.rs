//! Exercise the checked workers, not their blocking CLI gate drivers.
//! A single pool worker executes each actual wake. A FIFO barrier holds
//! the next wake for inspection; it never manufactures a delivery.
use super::*;
use crate::builtins::{probe_task_registry, task_mark_failed, ResumeJoin, TaskOutcome};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    Complete,
    SecondPredicate,
    SecondWait,
    TailQueued,
}

fn check(p: &Arc<CheckedProject>, owner_value: Option<i64>, first: TaskOutcome, stop: Stop) {
    let owned = owner_value.is_some();
    let name = if owned { "chain" } else { "graph" };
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
    let left = first == TaskOutcome::Completed;
    let selected = if left { 1 } else { 2 };
    let other = 3 - selected;
    let mut done = [false; 4];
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

    for (pc, slot) in path {
        // A repeated read of the terminal first target must already be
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
        let used = match (owned, pc) {
            (_, 1) => 0,
            (true, 2..=4) => 3,
            (true, 5..=7) => 6,
            (true, 8) => 7,
            (false, 2..=4) => 1,
            (false, 5..=7) => 2,
            _ => unreachable!(),
        };
        let strong = if owned {
            2 + usize::from(used >= 3) + usize::from(used >= 6)
        } else {
            1
        };
        assert_eq!(
            Arc::strong_count(&owner),
            strong,
            "PC{pc}: arm-local Arc escaped"
        );
        if !done[slot] {
            assert!(pool.rx.lock().unwrap().try_recv().is_err());
            if slot == other && stop == Stop::SecondWait {
                assert!(cancel_resume_probe(job));
                break;
            }
            if slot == 0 {
                match first {
                    TaskOutcome::Completed => {}
                    TaskOutcome::Cancelled => assert!(cancel_resume_probe(ids[0])),
                    TaskOutcome::Failed => task_mark_failed(ids[0]),
                }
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
        assert_eq!(
            *outcome,
            if slot == 0 {
                first
            } else {
                TaskOutcome::Completed
            }
        );
        let site = plan.site(frame.pc).unwrap();
        assert_eq!(site.task_slot, slot);
        assert_eq!(plan.unit_site(frame.pc).unwrap().await_id, site.await_id);
        assert_eq!(site.incoming_mask, (1_i64 << used) - 1);
        assert!(matches!(&frame.captures[slot],Some(SendValue::Handle {id,..}) if *id==ids[slot]));
        let actual =
            resume_target(&task_object(ids[slot]), pool.identity(), 0, Span::default()).unwrap();
        assert!(Arc::ptr_eq(frame.targets[slot].as_ref().unwrap(), &actual));
        for (i, spill) in frame.spills.iter().enumerate() {
            if i >= used {
                assert!(spill.is_none());
                continue;
            }
            assert!(
                match (owned, i, spill) {
                    (true, 1 | 4, Some(SendValue::Arc(held))) => Arc::ptr_eq(held, &owner),
                    (true, 2, Some(SendValue::Int(n))) => *n == value,
                    (true, 5, Some(SendValue::Int(n))) => *n == value * 2,
                    (true, 0 | 3 | 6, Some(SendValue::Bool(v)))
                    | (false, 0 | 1, Some(SendValue::Bool(v))) => *v == left,
                    _ => false,
                },
                "stale or non-projectable spill {i} at PC{pc}"
            );
        }
        // Cancel a ready frame after the second arm has retired its locals.
        if pc == 7 && stop == Stop::TailQueued {
            assert!(cancel_resume_probe(job));
        }
        assert!(pool.enqueue(work));
        held = hold_worker(&pool, Some(held));
        if (pc == 4 && stop == Stop::SecondPredicate) || (pc == 7 && stop == Stop::TailQueued) {
            break;
        }
    }

    let cancelled = matches!(stop, Stop::SecondWait | Stop::TailQueued);
    assert_eq!(
        probe_resume(job),
        (0, cancelled, stop == Stop::SecondPredicate)
    );
    assert_eq!(probe_scope(job), (0, true, true));
    assert_eq!(Arc::strong_count(&owner), 1);
    assert_eq!(pool.state.pending.load(Ordering::SeqCst), 0);
    assert_eq!(pool.resumable.load(Ordering::SeqCst), 0);
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(
            probe_resume(*id),
            (
                0,
                i == 0 && first == TaskOutcome::Cancelled,
                i == 0 && first == TaskOutcome::Failed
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

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_unit_graph_rearms_only_the_chosen_task_and_releases_both_owners() {
    let checked =
        |text: &str| build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap();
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
    check(
        &chain,
        Some(-7),
        TaskOutcome::Completed,
        Stop::SecondPredicate,
    );
    for first in [TaskOutcome::Completed, TaskOutcome::Cancelled] {
        check(&chain, Some(64), first, Stop::SecondWait);
        check(&chain, Some(64), first, Stop::TailQueued);
    }
}
