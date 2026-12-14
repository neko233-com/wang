//! Static source and recheck tests; no timer is armed.
use super::{check, reject_select};
use wang_core::{
    ast::ExprId,
    ir::{AsyncOutput, ResumeEdge, ResumePc, ResumeSlot, TaskOutcomeCase, TYPED_ASYNC_ENABLED},
};
const READY_CANCEL: &str = include_str!("typed_unit_task_after_ms.wang.txt");
const DYNAMIC: &str = include_str!("typed_unit_task_after_ms_dynamic.wang.txt");

#[test]
fn unit_external_timer_records_only_checked_producers_reads_and_terminal_pairs() {
    use TaskOutcomeCase::*;
    for (source, expected) in [
        (
            READY_CANCEL,
            &[
                ("deadline_success", Ready, false),
                ("deadline_cancelled", Cancelled, false),
                ("deadline_success", Ready, true),
            ][..],
        ),
        (DYNAMIC, &[("observe_failure", Failed, false)][..]),
    ] {
        let result = check(source);
        if !TYPED_ASYNC_ENABLED {
            assert!(result.is_err(), "no inline fallback");
            continue;
        }
        let p = result.unwrap();
        let ids = 0..p.resolutions.len() as ExprId;
        let starts = ids
            .clone()
            .filter(|&i| p.async_start(i).is_some())
            .collect::<Vec<_>>();
        assert_eq!(starts.len(), expected.len());
        let mut used = std::collections::BTreeSet::new();
        for (&id, &(name, cause, discarded)) in starts.iter().zip(expected) {
            let key = format!("m{}::{name}", p.entry);
            let start = p.async_start(id).unwrap();
            assert_eq!(start.target, key);
            assert_eq!(start.result, AsyncOutput::Unit);
            let s = p.async_timer_observer_for(&key).unwrap();
            assert_eq!(s.worker_key(), key);
            assert_eq!(s.expected(), cause);
            assert!(s.matches(&p));
            assert!(p.may_unwind_fallible_task(&key));
            let origin = s.producer(id).unwrap();
            let read = s.operand(id).unwrap();
            assert_eq!(p.async_timer_observer_producer(origin), Some(s));
            assert_eq!(p.async_timer_observer_site(id), Some(s));
            assert_eq!(s.start_for_producer(origin), Some(id));
            assert_eq!(s.discarded(id), discarded);
            assert!(s.start_for_producer(id).is_none());
            assert!(s.producer(origin).is_none());
            assert!(s.operand(read).is_none());
            assert!(!s.discarded(origin));
            for event in [origin, read, id] {
                assert!(used.insert(event));
            }
            let plan = p.continuation(&key).unwrap();
            assert_eq!(plan.slots, [ResumeSlot::Task]);
            assert!(
                plan.spills.is_empty()
                    && plan.deadline_start.is_none()
                    && plan.child_start.is_none()
            );
            assert_eq!((plan.packed_targets(), plan.packed_edges()), (0x10000, 0));
            let [site] = &plan.sites[..] else { panic!() };
            assert_eq!(
                (site.pc, site.task_slot, site.edge),
                (ResumePc::FIRST, 0, ResumeEdge::Stop)
            );
            let unit = plan.unit_site(ResumePc::FIRST).unwrap();
            assert!(unit.matches(&p, &p.functions[&key], plan));
            assert_ne!(unit.operand, read);
        }
        assert_eq!(
            ids.clone()
                .filter(|&id| p.async_timer_observer_producer(id).is_some())
                .count(),
            starts.len()
        );
        assert_eq!(
            ids.filter(|&id| p.async_timer_observer_site(id).is_some())
                .collect::<Vec<_>>(),
            starts
        );
    }
}

#[test]
fn unit_external_timer_renaming_and_other_valid_origins_rebuild_the_window() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (source, before, after, changed) in [
        (
            READY_CANCEL,
            "deadline_success",
            "observe_ready",
            READY_CANCEL
                .replace("deadline_success", "observe_ready")
                .replace("deadline_cancelled", "observe_stop")
                .replace("upstream", "source_handle")
                .replace("Task.AfterMs(40)", "Task.AfterMs(0)"),
        ),
        (
            DYNAMIC,
            "observe_failure",
            "observe_bad",
            DYNAMIC
                .replace("observe_failure", "observe_bad")
                .replace("computed(", "measured(")
                .replace("negative", "rejected_timer")
                .replace("(-1)", "(60001)"),
        ),
    ] {
        let p = check(source).unwrap();
        let renamed = changed.replace("must(", "require(");
        let q = check(&format!("fn extra()->int{{return 17;}}\n{renamed}")).unwrap();
        let old = p
            .async_timer_observer_for(&format!("m{}::{before}", p.entry))
            .unwrap();
        let new = q
            .async_timer_observer_for(&format!("m{}::{after}", q.entry))
            .unwrap();
        assert_eq!(old.expected(), new.expected());
        assert!(new.matches(&q));
        assert!(!old.matches(&q));
    }
}

#[test]
fn unit_external_timer_denies_foreign_alias_reuse_callback_and_nonterminal_discard() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    // Keep the multiline mutation exact on both LF and CRLF checkouts.
    let source = READY_CANCEL.replace("\r\n", "\n");
    for (from, to) in [
        (
            "let short = Task.AfterMs(40);",
            "let short = Task.Launch(main);",
        ),
        ("let short = Task.AfterMs(40);", "let short = zero;"),
        ("let short =", "var short ="),
        ("let delivered =", "let escaped = short; let delivered ="),
        ("deadline_success(short)", "deadline_success(zero)"),
        ("Assert(delivered.Join());", "Assert(short.Join());"),
        (
            "Assert(delivered.Join());",
            "Assert(delivered.Join()); let alias=short;",
        ),
        (
            "Assert(delivered.Join());",
            "Assert(delivered.Join()); Assert(delivered.Join());",
        ),
        ("Assert(!long.IsDone());", ""),
        ("Assert(!long.Cancel());", "Assert(!short.Cancel());"),
        (
            "Task.AfterMs(60000);\n    let waiting",
            "Task.AfterMs(0);\n    let waiting",
        ),
        (
            "deadline_success(final_timer);",
            "deadline_success(final_timer); Io.Println(1);",
        ),
        (
            "deadline_success(final_timer);",
            "deadline_success(final_timer); deadline_success(final_timer);",
        ),
        (
            "fn main() {",
            "fn hidden(t: Task) { deadline_success(t); } fn main() {",
        ),
        ("fn main() {", "fn hidden(){Task.Launch(main);} fn main() {"),
    ] {
        reject_select(&source, from, to);
    }
    // Other diagnostics can reject an async worker as an ordinary callback earlier.
    assert!(check(&READY_CANCEL.replace(
        "fn main() {",
        "fn hidden(t: Task){Task.Launch(deadline_success,t);} fn main() {"
    ))
    .is_err());
}

#[test]
fn unit_external_timer_rejects_wrong_terminal_metadata_and_replayed_duration() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (from, to) in [
        ("computed(-1)", "computed(60000)"),
        ("return ms;", "return 0;"),
        ("Io.Println(ms);", "Io.Println(ms); Io.Println(ms);"),
        ("Assert(negative.IsFailed());", ""),
        ("Assert(!negative.Cancel());", "Assert(!negative.Join());"),
        (
            "Task.DeadlineFailureCode(negative) == 1",
            "Task.DeadlineFailureCode(ready) == 1",
        ),
        (
            "Task.DeadlineFailureCode(timer) == 1",
            "Task.DeadlineFailureCode(timer) == 0",
        ),
        ("must(Task.DeadlineFailureCode(timer) == 1);", ""),
        (
            "TaskOutcome.Cancelled() => true",
            "TaskOutcome.Cancelled() => false",
        ),
        ("must(!ok);", "must(ok);"),
        ("if !value", "if value"),
        ("observe_failure(negative)", "observe_failure(ready)"),
    ] {
        reject_select(DYNAMIC, from, to);
    }
    reject_select(
        READY_CANCEL,
        "TaskOutcome.Failed() => true",
        "TaskOutcome.Failed() => false",
    );
}
