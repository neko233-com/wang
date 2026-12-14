//! The fixture is source data only. This group never launches a Wang task.
use std::sync::Arc;
use wang_core::{
    ast::{ExprId, ExprKind},
    checker::Res,
    driver::build_sources,
    ir::{
        executable_body, AsyncOutput, Inputs, PayloadLane, ResumeEdge, ResumePc, ResumeSlot,
        Statement, TaskOutcomeCase, TYPED_ASYNC_ENABLED,
    },
    CheckedProject, Diagnostic, Type,
};

const RACE: &str = include_str!("support/typed_unit_race.wang.txt");
const OBSERVE: &str = r#"
fn finished() {}
async fn observe(target:Task, out:Channel<int32>) {
    let result = await target;
    let code:int32 = match (result) {
        TaskOutcome.Ready() => 1,
        TaskOutcome.Cancelled() => 2,
        TaskOutcome.Failed() => 3
    };
    out.TrySend(code);
}
fn main() {
    let target = Task.Launch(finished);
    let out:Channel<int32> = Channel.Create(1);
    let job = observe(target, out);
    job.Join();
}
"#;

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn captured_unit_proof_is_a_single_direct_wait_not_a_produced_child_or_deadline() {
    for (source, name, owner) in [(RACE, "waiter", true), (OBSERVE, "observe", false)] {
        let checked = check(source);
        if !TYPED_ASYNC_ENABLED {
            assert!(
                checked.is_err(),
                "default must not run a Unit observer inline"
            );
            continue;
        }
        let p = checked.unwrap();
        let key = format!("m{}::{name}", p.entry);
        let worker = &p.functions[&key];
        let starts = (0..p.resolutions.len() as ExprId)
            .filter_map(|id| p.async_start(id))
            .collect::<Vec<_>>();
        assert_eq!(starts.len(), 1);
        assert_eq!(starts[0].target, key);
        assert_eq!(starts[0].result, AsyncOutput::Unit);
        assert!(!p.is_async_producer(&key));
        let plan = p.continuation(&key).unwrap();
        let unit = plan.unit_await.as_ref().unwrap();
        assert!(unit.matches(&p, worker, plan));
        assert_eq!(unit.binding, "target");
        let mut expected = vec![ResumeSlot::Task, ResumeSlot::Channel];
        if owner {
            expected.push(ResumeSlot::RetainedArc);
        }
        assert_eq!(plan.slots, expected);
        assert_eq!(plan.packed_targets(), 1 << 16);
        assert_eq!(plan.packed_edges(), 0);
        assert!(plan.child_start.is_none() && plan.deadline_start.is_none());
        let site = plan.site(ResumePc::FIRST).unwrap();
        assert_eq!(site.edge, ResumeEdge::Stop);
        assert_eq!(site.await_id, unit.await_id);
        let body = executable_body(&p, worker).unwrap().unwrap();
        let Statement::Bind { init, .. } = &site.instructions(body).unwrap()[0].op else {
            panic!()
        };
        let Res::Compute { op } = p.resolutions[init.id as usize] else {
            panic!()
        };
        assert_eq!(op.opcode(), "await.unit");
        assert!(matches!(op.bind(init).unwrap(), Inputs::AwaitUnit(e)
            if e.id == unit.operand && matches!(&e.kind,ExprKind::Ident(n) if n=="target")));
        for case in [
            TaskOutcomeCase::Ready,
            TaskOutcomeCase::Cancelled,
            TaskOutcomeCase::Failed,
        ] {
            let expected = case.unit_descriptor(p.entry);
            assert_ne!(expected.enum_key(), case.descriptor(p.entry).enum_key());
            assert_eq!(expected.lane(), PayloadLane::Unit);
            assert_eq!(
                p.types[init.id as usize],
                Type::PayloadEnum(expected.enum_key().into())
            );
            assert_eq!(
                p.resolutions
                    .iter()
                    .filter(|r| matches!(r,Res::PayloadPattern{case,..} if case == &expected))
                    .count(),
                1
            );
        }
        let mut wrong = unit.clone();
        wrong.operand = wrong.await_id;
        assert!(!wrong.matches(&p, worker, plan));
        let mut wrong = plan.clone();
        wrong.sites[0].task_slot = 1;
        assert!(!unit.matches(&p, worker, &wrong));
        assert!(!unit.matches(&p, &p.functions[&format!("m{}::main", p.entry)], plan));
    }
}

#[test]
fn unit_rejects_forged_results_and_unproved_capture_or_exit_paths() {
    for (source, old, new, code) in [
        (OBSERVE,"TaskOutcome.Ready()","TaskOutcome.Ready(v)",Some("E_PAYLOAD_ENUM_PATTERN")),
        (OBSERVE,"TaskOutcome.Cancelled()","TaskOutcome.Pending()",Some("E_PAYLOAD_ENUM_PATTERN")),
        (OBSERVE,"TaskOutcome.Failed() => 3","_ => 3",Some("E_ASYNC_UNPROVEN")),
        (OBSERVE,",\n        TaskOutcome.Failed() => 3","",Some("E_MATCH_MISSING")),
        (OBSERVE,"await target;","await target.Join();",None),
        (OBSERVE,"let result = await target;","let alias = target; let result = await alias;",Some("E_ASYNC_UNPROVEN")),
        (OBSERVE,"let result = await target;","let target = target; let result = await target;",Some("E_ASYNC_UNPROVEN")),
        (OBSERVE,"let code:","let again = await target; let code:",Some("E_ASYNC_UNPROVEN")),
        (OBSERVE,"observe(target, out);","observe(Task.Launch(finished), out);",Some("E_ASYNC_UNPROVEN")),
        (OBSERVE,"observe(target, out);","observe(Task.AfterMs(1), out);",None),
        (OBSERVE,"let job = observe(target, out);","let job = Task.LaunchResumable(observe, target, out);",Some("E_TASK_RESUME_UNPROVEN")),
        (OBSERVE,"let job = observe(target, out);","let job = observe(target, out); let other = Task.LaunchResumable(observe, target, out);",Some("E_TASK_RESUME_UNPROVEN")),
        (OBSERVE,"out.TrySend(code);","out.Send(code);",Some("E_ASYNC_UNPROVEN")),
        (RACE,"out.TrySend(shared.Get());","out.TrySend(shared.Clone().Get());",Some("E_ASYNC_UNPROVEN")),
        (RACE,"waiter(target, out, shared);","waiter(target, out, shared.Clone());",Some("E_ASYNC_UNPROVEN")),
    ] {
        let src = source.replace(old,new);
        assert_ne!(src,source);
        let errors = check(&src).unwrap_err();
        if let (true, Some(code)) = (TYPED_ASYNC_ENABLED, code) {
            assert!(errors.iter().any(|d| d.code.as_deref()==Some(code) && d.span.is_some()),"{new}: {errors:?}");
        }
    }
}

const JOIN: &str = include_str!("support/typed_unit_join.wang.txt");
const WORKERS: &str = include_str!("support/typed_unit_workers.wang.txt");
const LIMIT: &str = include_str!("support/typed_unit_limit_drain.wang.txt");

fn check_matrix(source: &str, expected: &[(&str, &[ResumeSlot], usize)]) {
    let result = check(source);
    if !TYPED_ASYNC_ENABLED {
        assert!(
            result.is_err(),
            "the legacy compiler must not accept migrated source"
        );
        return;
    }
    let p = result.unwrap();
    let starts = (0..p.resolutions.len() as ExprId)
        .filter_map(|id| p.async_start(id))
        .collect::<Vec<_>>();
    assert_eq!(
        starts.len(),
        expected.iter().map(|row| row.2).sum::<usize>()
    );
    for &(name, slots, count) in expected {
        let key = format!("m{}::{name}", p.entry);
        assert_eq!(
            starts
                .iter()
                .filter(|s| s.target == key && s.result == AsyncOutput::Unit)
                .count(),
            count
        );
        let plan = p.continuation(&key).unwrap();
        assert_eq!(plan.slots, slots);
        assert_eq!(plan.packed_targets(), 1 << 16);
        assert_eq!(plan.packed_edges(), 0);
        assert!(plan
            .unit_await
            .as_ref()
            .unwrap()
            .matches(&p, &p.functions[&key], plan));
    }
    if source == JOIN {
        // Propagating the failure bit through the arithmetic helper is needed
        // for the cloned Arc to be cleaned on the divide-by-zero edge.
        assert!(p.may_unwind_fallible_task(&format!("m{}::division", p.entry)));
    }
}

#[test]
fn single_site_capture_matrix_includes_drain_only_starts_and_fallible_helpers() {
    use ResumeSlot::*;
    check_matrix(WORKERS, &[("dormant", &[Task, RetainedArc], 1)]);
    check_matrix(
        LIMIT,
        &[("dropped_handle", &[Task, RetainedArc, Scalar], 3)],
    );
    check_matrix(
        JOIN,
        &[
            ("waiter", &[Task, Channel, RetainedArc, Scalar], 3),
            ("static_waiter", &[Task, Channel], 3),
            ("alias_waiter", &[Task, Channel, RetainedArc, Scalar], 1),
            ("scalar_waiter", &[Task, Channel, Scalar, Scalar], 1),
        ],
    );
    let literal = RACE.replace("out.TrySend(shared.Get());", "out.TrySend(1);");
    check_matrix(&literal, &[("waiter", &[Task, Channel, RetainedArc], 1)]);
}

#[test]
fn unit_closure_walks_helpers_and_branches_and_rejects_a_second_target_or_escaped_outcome() {
    let nested = format!(
        "async fn old(t:Task) {{ let ok=await t.Join(); }}\n{}",
        OBSERVE.replace(
            "out.TrySend(code);",
            "Task.LaunchResumable(old, target); out.TrySend(code);"
        )
    );
    let outside = format!("{OBSERVE}\nfn other(t:Task, out:Channel<int32>) {{ observe(t,out); }}");
    let second = OBSERVE
        .replace(
            "observe(target:Task, out:Channel<int32>)",
            "observe(target:Task, out:Channel<int32>, other:Task)",
        )
        .replace("observe(target, out);", "observe(target, out, target);");
    let unbounded = JOIN
        .replace(
            "value: float32, enabled: bool",
            "value: float32, enabled: bool, extra: int",
        )
        .replace("13.75, true);", "13.75, true, 0);");
    for source in [
        nested,
        outside,
        second,
        unbounded,
        JOIN.replace(
            "return 81 / denominator;",
            "Time.SleepMs(1); return 81 / denominator;",
        ),
        JOIN.replace("out.TrySend(7);", "out.Send(7);"),
        JOIN.replace("out.TrySend(5);", "let leaked = result; out.TrySend(5);"),
        JOIN.replace(
            "out.TrySend(3);",
            "let ignored = await target; out.TrySend(3);",
        ),
        LIMIT.replace("target, owner, 2);", "target, owner, 1 + 1);"),
    ] {
        let errors = check(&source).unwrap_err();
        if TYPED_ASYNC_ENABLED {
            assert!(
                errors
                    .iter()
                    .any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN") && e.span.is_some()),
                "{errors:?}"
            );
        }
    }
}

#[test]
fn retained_join_still_uses_the_status_projection() {
    let source = RACE
        .replace(
            &RACE[RACE.find("let result =").unwrap()..RACE.find("if completed").unwrap()],
            "let completed = await target.Join();\n    ",
        )
        .replace(
            "waiter(target, out, shared);",
            "Task.LaunchResumable(waiter, target, out, shared);",
        );
    let p = check(&source).unwrap();
    let plan = p.continuation(&format!("m{}::waiter", p.entry)).unwrap();
    assert!(plan.unit_await.is_none() && plan.child_start.is_none());
    let Res::Compute { op } = p.resolutions[plan.sites[0].await_id as usize] else {
        panic!()
    };
    assert_eq!(op.opcode(), "await.task.join.sync");
}

const TWO_JOINS: &str = include_str!("support/typed_unit_two_joins.wang.txt");
const TWO_RACE: &str = include_str!("support/typed_unit_two_race.wang.txt");
const TWO_WORKERS: &str = include_str!("support/typed_unit_two_workers.wang.txt");

#[test]
fn unit_pair_maps_distinct_deliveries_and_ordinary_spills_even_for_repeated_handles() {
    let cases: &[(&str, &[(&str, &[&str])], usize)] = &[
        (
            TWO_JOINS,
            &[
                ("work", &["first_ok", "retained", "saved"]),
                ("partial", &["a", "held", "saved"]),
                ("final_trap", &["a", "held", "saved"]),
                ("drain_two", &["started"]),
            ],
            8,
        ),
        (TWO_RACE, &[("waiter", &["a", "held"])], 1),
        (TWO_WORKERS, &[("middle", &["a", "retained"])], 1),
    ];
    assert!(TWO_JOINS.contains("work(immediate, immediate, out, owner)"));
    for &(source, workers, count) in cases {
        let result = check(source);
        if !TYPED_ASYNC_ENABLED {
            assert!(result.is_err());
            continue;
        }
        let p = result.unwrap();
        assert_eq!(
            (0..p.resolutions.len() as ExprId)
                .filter_map(|id| p.async_start(id))
                .count(),
            count
        );
        for &(name, bindings) in workers {
            let key = format!("m{}::{name}", p.entry);
            let worker = &p.functions[&key];
            let plan = p.continuation(&key).unwrap();
            let [first, second] = plan.sites.as_slice() else {
                panic!("not a pair")
            };
            let a = plan.unit_site(first.pc).unwrap();
            let b = plan.unit_site(second.pc).unwrap();
            assert!(a.matches(&p, worker, plan));
            assert_eq!(plan.unit_await.as_ref(), Some(a));
            assert_ne!(a.await_id, b.await_id);
            assert_ne!(a.operand, b.operand);
            assert_eq!((&*a.binding, &*b.binding), ("first", "second"));
            assert_eq!(first.edge, ResumeEdge::Jump(second.pc));
            assert_eq!(second.edge, ResumeEdge::Stop);
            assert_eq!((first.task_slot, second.task_slot), (0, 1));
            assert_eq!((plan.packed_targets(), plan.packed_edges()), (0x30004, 2));
            assert_eq!(
                plan.spills
                    .iter()
                    .map(|s| s.binding.as_str())
                    .collect::<Vec<_>>(),
                bindings
            );
            assert!(plan
                .spills
                .iter()
                .all(|s| !matches!(s.ty, Type::PayloadEnum(_))));
            let mask = (1i64 << bindings.len()) - 1;
            assert_eq!(
                (
                    first.incoming_mask,
                    first.new_spill_mask,
                    first.outgoing_mask
                ),
                (0, mask, mask)
            );
            assert_eq!(
                (
                    second.incoming_mask,
                    second.new_spill_mask,
                    second.outgoing_mask
                ),
                (mask, 0, mask)
            );
        }
        if source == TWO_JOINS {
            for helper in ["signed", "divide", "consume", "never"] {
                assert!(p.may_unwind_fallible_task(&format!("m{}::{helper}", p.entry)));
            }
        }
    }
}

#[test]
fn unit_pair_keeps_all_twelve_spills_and_rejects_a_thirteenth() {
    let marker = "let outcome_second_ok = await second;";
    let prefix = (0..9)
        .map(|i| format!("let s{i} = {i}; "))
        .collect::<String>();
    let source = TWO_JOINS.replace(marker, &format!("{prefix}{marker}"));
    let result = check(&source);
    if TYPED_ASYNC_ENABLED {
        let p = result.unwrap();
        let key = format!("m{}::work", p.entry);
        let plan = p.continuation(&key).unwrap();
        assert!(plan
            .unit_await
            .as_ref()
            .unwrap()
            .matches(&p, &p.functions[&key], plan));
        assert_eq!(plan.spills.len(), 12);
        assert_eq!(plan.spills[11].binding, "s8");
        assert_eq!(plan.sites[1].incoming_mask, 4095);
    } else {
        assert!(result.is_err());
    }
    let excess = source.replace(marker, &format!("let s9 = 9; {marker}"));
    assert!(check(&excess).is_err());
}

#[test]
fn unit_pair_rejects_unproved_operands_transfers_cleanup_and_aliases() {
    for (old, new) in [
        (
            "outcome_second_ok = await second;",
            "outcome_second_ok = await first;",
        ),
        (
            "outcome_first_ok = await first;",
            "outcome_first_ok = await second;",
        ),
        (
            "outcome_second_ok = await second;",
            "outcome_second_ok = await second.Join();",
        ),
        (
            "let outcome_second_ok",
            "let third = await first; let outcome_second_ok",
        ),
        (
            "let outcome_second_ok",
            "let escaped = outcome_first_ok; let outcome_second_ok",
        ),
        (
            "let outcome_second_ok",
            "let copied = retained.Clone(); let outcome_second_ok",
        ),
        (
            "let outcome_second_ok",
            "var mutable = 1; let outcome_second_ok",
        ),
        ("match (outcome_second_ok)", "match (outcome_first_ok)"),
        ("out.TrySend(saved);", "out.Send(saved);"),
        (
            "return 28 / divisor;",
            "Time.SleepMs(1); return 28 / divisor;",
        ),
        (
            "out.TrySend(signed(second_ok, saved + retained.Get()));",
            "out.Send(saved);",
        ),
        (
            "work(immediate, immediate, out, owner);",
            "Task.LaunchResumable(work, immediate, immediate, out, owner);",
        ),
    ] {
        let changed = TWO_JOINS.replace(old, new);
        assert_ne!(changed, TWO_JOINS);
        let errors = check(&changed).unwrap_err();
        if TYPED_ASYNC_ENABLED {
            assert!(errors.iter().any(|e| e.span.is_some()), "{new}: {errors:?}");
        }
    }
}
