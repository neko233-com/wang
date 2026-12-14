//! The fixture is source data only. This group never launches a Wang task.
#[path = "support/checked_unit_external_timer.rs"]
mod checked_unit_external_timer;
#[path = "support/checked_unit_local_deadline.rs"]
mod checked_unit_local_deadline;
#[path = "support/checked_unit_local_deadline_workers.rs"]
mod checked_unit_local_deadline_workers;
#[path = "support/checked_unit_parity.rs"]
mod checked_unit_parity;
#[path = "support/checked_unit_scheduled.rs"]
mod checked_unit_scheduled;
#[path = "support/checked_unit_store.rs"]
mod checked_unit_store;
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

const CHAIN: &str = include_str!("support/typed_unit_chain.wang.txt");
const CHAIN_WORKERS: &str = include_str!("support/typed_unit_chain_workers.wang.txt");

#[test]
fn unit_triple_preserves_both_transfer_epochs_and_distinct_repeated_target_ids() {
    use ResumeSlot::{Channel, RetainedArc, Scalar, Task};
    for (source, name, bindings, first_mask, slots, targets) in [
        (
            CHAIN,
            "chain",
            &["a", "x", "b", "y"][..],
            3,
            [Task, Task, Task, Channel],
            0x70024,
        ),
        (
            CHAIN,
            "spill_failure",
            &["a", "held1", "b", "held2", "saved"][..],
            3,
            [Task, Task, RetainedArc, Scalar],
            0x30004,
        ),
        (
            CHAIN_WORKERS,
            "parked",
            &["a", "b"][..],
            1,
            [Task, Task, Task, Channel],
            0x70024,
        ),
    ] {
        let checked = check(source);
        if !TYPED_ASYNC_ENABLED {
            assert!(checked.is_err());
            continue;
        }
        let p = checked.unwrap();
        let key = format!("m{}::{name}", p.entry);
        let plan = p.continuation(&key).unwrap();
        assert!(plan
            .unit_await
            .as_ref()
            .unwrap()
            .matches(&p, &p.functions[&key], plan));
        assert_eq!(plan.slots, slots);
        assert_eq!(
            (plan.packed_targets(), plan.packed_edges()),
            (targets, 0x402)
        );
        let [a, b, c] = plan.sites.as_slice() else {
            panic!("three waits required")
        };
        let end_slot = if name == "spill_failure" { 0 } else { 2 };
        assert_eq!([a.task_slot, b.task_slot, c.task_slot], [0, 1, end_slot]);
        assert_eq!(
            [a.edge, b.edge, c.edge],
            [
                ResumeEdge::Jump(b.pc),
                ResumeEdge::Jump(c.pc),
                ResumeEdge::Stop
            ]
        );
        let mut ids = std::collections::BTreeSet::new();
        for site in &plan.sites {
            let proof = plan.unit_site(site.pc).unwrap();
            assert_eq!(proof.binding, p.functions[&key].params[site.task_slot].0);
            assert_eq!(proof.await_id, site.await_id);
            assert!(ids.insert(proof.await_id) && ids.insert(proof.operand));
            assert_eq!(site.writeback_mask, 0);
        }
        assert_eq!(
            plan.spills
                .iter()
                .map(|s| s.binding.as_str())
                .collect::<Vec<_>>(),
            bindings
        );
        let full = (1i64 << bindings.len()) - 1;
        let masks = |i: usize| {
            let s = &plan.sites[i];
            (s.incoming_mask, s.new_spill_mask, s.outgoing_mask)
        };
        assert_eq!(masks(0), (0, first_mask, first_mask));
        assert_eq!(masks(1), (first_mask, full ^ first_mask, full));
        assert_eq!(masks(2), (full, 0, full));
        for spill in &plan.spills {
            assert!(!matches!(spill.ty, Type::PayloadEnum(_)));
            assert_eq!(
                matches!(spill.ty, Type::Arc(_)),
                matches!(spill.binding.as_str(), "held1" | "held2")
            );
        }
        if name == "spill_failure" {
            for helper in ["sign", "divide", "consume", "never", "asNumber"] {
                assert!(p.may_unwind_fallible_task(&format!("m{}::{helper}", p.entry)));
            }
        }
    }
    // Only a source check: this deliberately changes the externally gated test.
    let same = CHAIN_WORKERS.replace("parked(a, b, c, out)", "parked(a, a, a, out)");
    assert_ne!(same, CHAIN_WORKERS);
    assert_eq!(check(&same).is_ok(), TYPED_ASYNC_ENABLED);
}

#[test]
fn unit_triple_driver_is_a_checked_call_not_a_queued_start_or_a_name_whitelist() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let source = CHAIN.replace("drive(", "control(");
    let p = check(&source).unwrap();
    assert!(p.is_async_driver(&format!("m{}::control", p.entry)));
    assert!(!p.is_async_driver(&format!("m{}::main", p.entry)));
    assert!(!p.is_async_driver(&format!("m{}::chain", p.entry)));
    assert!(!p.is_async_driver("control"));
    let mut calls = 0;
    let mut starts = 0;
    for (index, resolution) in p.resolutions.iter().enumerate() {
        let id = index as ExprId;
        let driver = p.is_async_driver_call(id, p.entry, "control");
        assert_eq!(
            driver,
            matches!(resolution, Res::Fn {module,name,..} if *module==p.entry && name=="control")
        );
        assert!(!p.is_async_driver_call(id, p.entry + 1, "control"));
        assert!(!p.is_async_driver_call(id, p.entry, "chain"));
        if driver {
            assert!(p.async_start(id).is_none());
            calls += 1;
        }
        if let Some(start) = p.async_start(id) {
            assert_eq!(start.result, AsyncOutput::Unit);
            starts += 1;
        }
    }
    assert_eq!((calls, starts), (2, 3));
    assert!(!p.is_async_driver_call(ExprId::MAX, p.entry, "control"));
}

#[test]
fn unit_triple_rejects_unowned_driver_edges_and_unproved_capture_epochs() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (before, after) in [
        ("await third;", "await second;"),
        ("outcome_c = await first;", "outcome_c = await next;"),
        ("let held2 = owner.Clone();", "let held2 = held1.Clone();"),
        (
            "let held2 = owner.Clone();",
            "let held2 = owner.Clone(); let escaped = outcome_b;",
        ),
        (
            "let outcome_c = await third;",
            "let extra = await second; let outcome_c = await third;",
        ),
        ("fn drive(", "pub fn drive("),
        ("fn empty() {}", "fn empty() { drive(1); }"),
        ("fn empty() {}", "fn empty() { return; drive(1); }"),
        ("fn empty() {}", "fn empty() { main(); }"),
        (
            "fn drive(cancel_pc: int) {",
            "fn drive(cancel_pc: int) { drive(2);",
        ),
        ("drive(4);", "let again = drive; drive(4);"),
        ("drive(4);", "let again = Task.Launch(drive,4);"),
        ("drive(4);", "let again = Task.Launch(main);"),
        ("drive(4);", "wang func drive(4);"),
        ("drive(4);", "let drive = 4; drive(4);"),
        ("drive(4);", "main();"),
        (
            "let worker = chain(a, b, c, out);",
            "let extra = chain(a, b, c, out); let worker = chain(a, b, c, out);",
        ),
        (
            "let worker = chain(a, b, c, out);",
            "chain(a, b, c, out); let worker = chain(a, b, c, out);",
        ),
    ] {
        let changed = CHAIN.replacen(before, after, 1);
        assert_ne!(changed, CHAIN);
        let errors = check(&changed).unwrap_err();
        assert!(
            errors.iter().any(|d| d.span.is_some()),
            "{after}: {errors:?}"
        );
        if matches!(
            after,
            "await second;"
                | "outcome_c = await next;"
                | "pub fn drive("
                | "main();"
                | "fn empty() { drive(1); }"
        ) {
            assert!(
                errors
                    .iter()
                    .any(|d| d.code.as_deref() == Some("E_ASYNC_UNPROVEN")),
                "{after}: {errors:?}"
            );
        }
    }
    let never_called = CHAIN.replace("drive(pc);", "").replace("drive(4);", "");
    assert!(check(&never_called)
        .unwrap_err()
        .iter()
        .any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN")));
}

const SEQUENCE: &str = include_str!("support/typed_unit_sequence_limit.wang.txt");

#[test]
fn unit_capacity_authenticates_each_wait_without_spending_a_delivery_slot() {
    use wang_core::types::IntTy;
    let checked = check(SEQUENCE);
    if !TYPED_ASYNC_ENABLED {
        assert!(checked.is_err());
        return;
    }
    let p = checked.unwrap();
    let key = format!("m{}::maximum", p.entry);
    let worker = &p.functions[&key];
    let plan = p.continuation(&key).unwrap();
    assert!(plan.unit_await.as_ref().unwrap().matches(&p, worker, plan));
    assert_eq!(plan.slots, [ResumeSlot::Task]);
    assert_eq!(plan.sites.len(), 8);
    assert_eq!(
        (plan.packed_targets(), plan.packed_edges()),
        (0x10000, 0x0080_4020_1008_0402)
    );
    assert_eq!(plan.spills.len(), 12);
    let names = [
        "a0", "s0", "s1", "a1", "s2", "a2", "s3", "a3", "s4", "a4", "a5", "a6",
    ];
    for (spill, name) in plan.spills.iter().zip(names) {
        assert_eq!(spill.binding, name);
        assert_eq!(
            spill.ty,
            if name.starts_with('a') {
                Type::Bool
            } else {
                Type::Int(IntTy::I32)
            }
        );
        assert!(!spill.mutable);
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut incoming = 0i64;
    for (index, outgoing) in [7i64, 31, 127, 511, 1023, 2047, 4095, 4095]
        .into_iter()
        .enumerate()
    {
        let site = &plan.sites[index];
        assert_eq!((site.pc.number(), site.task_slot), (index + 1, 0));
        assert_eq!(
            site.edge,
            plan.sites
                .get(index + 1)
                .map_or(ResumeEdge::Stop, |s| ResumeEdge::Jump(s.pc))
        );
        assert_eq!(
            (
                site.incoming_mask,
                site.new_spill_mask,
                site.outgoing_mask,
                site.writeback_mask
            ),
            (incoming, incoming ^ outgoing, outgoing, 0)
        );
        let proof = plan.unit_site(site.pc).unwrap();
        assert_eq!(proof.binding, "target");
        assert_eq!(proof.await_id, site.await_id);
        assert!(ids.insert(proof.await_id) && ids.insert(proof.operand));
        incoming = outgoing;
    }
    let main = &p.functions[&p.main_key().unwrap()];
    let body = executable_body(&p, main).unwrap().unwrap();
    let calls: Vec<_> = body
        .instructions
        .iter()
        .filter_map(|ins| match &ins.op {
            Statement::Evaluate(expr) => p.async_start(expr.id),
            _ => None,
        })
        .collect();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        (&calls[0].target, calls[0].result),
        (&key, AsyncOutput::Unit)
    );
    assert!(!p.is_async_driver(&main.key));
    let renamed = SEQUENCE
        .replace("maximum(", "at_limit(")
        .replace("target", "dependency")
        .replace("a0", "first");
    assert!(check(&renamed).is_ok());
}

#[test]
fn unit_capacity_rejects_unowned_starts_profile_drift_and_both_overflows() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let rejected = |source: &str, detail: &str| {
        assert_ne!(source, SEQUENCE);
        let errors = check(source).unwrap_err();
        assert!(
            errors.iter().any(|d| d.span.is_some()
                && d.code.as_deref() == Some("E_ASYNC_UNPROVEN")
                && d.message.contains(detail)),
            "{detail}: {errors:?}"
        );
    };
    let ninth = SEQUENCE.replace(
        "if a0",
        "let outcome_a8 = await target;
        let a8 = match (outcome_a8) { TaskOutcome.Ready() => true,
            TaskOutcome.Cancelled() => false, TaskOutcome.Failed() => false }; if a0",
    );
    rejected(&ninth, "eight suspension sites");
    rejected(
        &SEQUENCE.replace("let outcome_a7", "let extra = 9; let outcome_a7"),
        "twelve spill slots",
    );
    rejected(
        &SEQUENCE.replace("let s1 = 5;", "").replace("s1 + ", ""),
        "twelve-slot",
    );
    rejected(
        &SEQUENCE
            .replace("let s1 = 5;", "")
            .replace("let s2 = 7;", "let s1 = 5; let s2 = 7;"),
        "twelve-slot",
    );
    rejected(
        &SEQUENCE
            .replace("let s2 = 7;", "let s2 = true;")
            .replace("s2 + ", "7 + "),
        "twelve-slot",
    );
    rejected(
        &SEQUENCE
            .replace("target: Task", "target: Task, second: Task")
            .replace("maximum(upstream);", "maximum(upstream, upstream);"),
        "unsupported Unit capture",
    );
    for new in [
        "let named = maximum(upstream);",
        "maximum(upstream); maximum(upstream);",
        "if true { maximum(upstream); }",
        "maximum(upstream); main();",
        "let escape = Task.Launch(main); maximum(upstream);",
    ] {
        rejected(&SEQUENCE.replace("maximum(upstream);", new), "");
    }
    // Each shorter program is still well typed: preserve the Boolean
    // binding used by the final conjunction, remove only its suspension.
    let mut shorter = SEQUENCE.to_string();
    for pc in (4..=7).rev() {
        let begin = shorter.find(&format!("let outcome_a{pc} =")).unwrap();
        let end = begin + shorter[begin..].find("};").unwrap() + 2;
        shorter.replace_range(begin..end, &format!("let a{pc} = true;"));
        rejected(&shorter, "unsupported Unit capture");
    }
}

const SCOPE_RACE: &str = include_str!("support/typed_unit_scope_race.wang.txt");

#[test]
fn unit_scope_certifies_one_role_bound_callback_not_an_ordinary_driver() {
    let checked = check(SCOPE_RACE);
    if !TYPED_ASYNC_ENABLED {
        assert!(checked.is_err());
        return;
    }
    let p = checked.unwrap();
    let parent = format!("m{}::parent", p.entry);
    let child = format!("m{}::continuation", p.entry);
    let proof = p.async_scope_parent(&parent).unwrap();
    assert!(proof.matches(&p));
    assert_eq!(proof.parent_key(), parent);
    assert_eq!(proof.child_key(), child);
    assert_eq!(proof.parent_slots(), [0, 1, 2]);
    assert!(!p.is_async_driver(&parent));
    assert!(p.continuation(&parent).is_none());
    assert!(p.async_scope_parent(&child).is_none());
    assert!(p.continuation(&child).unwrap().unit_await.is_some());
    let mut launches = 0;
    let mut starts = 0;
    let mut observations = 0;
    for (i, r) in p.resolutions.iter().enumerate() {
        let id = i as ExprId;
        if let Some(bound) = p.async_scope_for_launch(id) {
            assert_eq!(proof, bound);
            assert!(matches!(r,Res::Builtin{name} if name=="Task.LaunchScoped"));
            assert!(p.async_start(id).is_none());
            launches += 1;
        }
        if let Some(bound) = p.async_scope_for_start(id) {
            assert_eq!(proof, bound);
            assert_eq!(p.async_start(id).unwrap().target, child);
            assert!(matches!(r,Res::Fn{name,..} if name=="continuation"));
            starts += 1;
        }
        if let Some(bound) = p.async_scope_for_receive(id) {
            assert_eq!(proof, bound);
            assert!(matches!(r,Res::Method{name} if name=="Receive"));
            observations += 1;
        }
    }
    assert_eq!((launches, starts, observations), (1, 1, 1));

    // Changing the names and the order of the three independent roles
    // cannot change the permission, or make it a name-based entrypoint.
    let changed = SCOPE_RACE
        .replace(
            "fn parent(target: Task, children: Channel<Task>, effects: Channel<int>)",
            "fn relay(effects: Channel<int>, children: Channel<Task>, target: Task)",
        )
        .replace(
            "Task.LaunchScoped(parent, target, children, effects)",
            "Task.LaunchScoped(relay, effects, children, target)",
        );
    let q = check(&changed).unwrap();
    let rebound = q
        .async_scope_parent(&format!("m{}::relay", q.entry))
        .unwrap();
    assert_eq!(rebound.parent_slots(), [2, 1, 0]);
    assert!(rebound.matches(&q));
    assert!(!proof.matches(&q));
}

#[test]
fn unit_scope_rejects_unproved_incoming_edges_and_nonexclusive_channels() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (before, after) in [
        ("fn parent(", "pub fn parent("),
        ("Task.LaunchScoped(parent,", "Task.Launch(parent,"),
        (
            "Task.LaunchScoped(parent,",
            "Task.LaunchWith(Cancel.Token(), parent,",
        ),
        ("let scope =", "var scope ="),
        ("let child =", "var child ="),
        ("let child =", "scope.Cancel(); let child ="),
        ("let scope =", "let callback = parent; let scope ="),
        (
            "let scope =",
            "parent(target,children,effects); let scope =",
        ),
        (
            "let scope =",
            "wang func parent(target, children, effects); let scope =",
        ),
        ("let scope =", "if false { main(); } let scope ="),
        ("let scope =", "let c = children; let scope ="),
        ("let scope =", "if false { children.Close(); } let scope ="),
        ("let scope =", "children.Send(target); let scope ="),
        (
            "let trigger =",
            "if false { children.Receive(); } let trigger =",
        ),
        (
            "children: Channel<Task> = Channel.Create(1)",
            "children: Channel<Task> = Channel.Create(2)",
        ),
        (
            "children: Channel<Task> = Channel.Create(1)",
            "children: Channel<Task> = Channel.Buffered(1)",
        ),
        (
            "children: Channel<Task> = Channel.Create(1)",
            "children: Channel<Task> = Channel.Create(0)",
        ),
        (
            "children.Send(continuation(",
            "children.TrySend(continuation(",
        ),
        (
            "children.Send(continuation(",
            "children.SendBlocking(continuation(",
        ),
        (
            "children.Send(continuation(",
            "let alias = children; alias.Send(continuation(",
        ),
        (
            "children.Send(continuation(",
            "Io.Println(0); children.Send(continuation(",
        ),
        (
            "let target = Task.Launch(gate_worker, ready, gate);",
            "let original = Task.Launch(gate_worker, ready, gate); let target = original;",
        ),
    ] {
        let changed = SCOPE_RACE.replacen(before, after, 1);
        assert_ne!(changed, SCOPE_RACE);
        let errors = check(&changed).unwrap_err();
        assert!(
            errors.iter().any(|e| e.span.is_some()),
            "{after}: {errors:?}"
        );
        if !matches!(
            after,
            "Task.LaunchWith(Cancel.Token(), parent,"
                | "wang func parent(target, children, effects); let scope ="
                | "children: Channel<Task> = Channel.Create(0)"
        ) {
            assert!(
                errors
                    .iter()
                    .any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN")),
                "{after}: {errors:?}"
            );
        }
    }
}

const MODES: &str = include_str!("support/typed_unit_exercise_scope.wang.txt");

#[test]
fn unit_scope_binds_both_entries_to_one_immutable_observer_and_one_driver() {
    let source = check(MODES);
    if !TYPED_ASYNC_ENABLED {
        assert!(source.is_err(), "default cannot run an observer inline");
        return;
    }
    let p = source.unwrap();
    let key = format!("m{}::parent", p.entry);
    let driver = format!("m{}::exercise_scope", p.entry);
    assert!(p.is_async_driver(&driver));
    assert!(!p.is_async_driver(&key));
    let scope = p.async_scope_parent(&key).unwrap();
    assert!(scope.matches(&p));
    assert_eq!(scope.parent_slots(), [0, 3, 2]);
    assert_eq!(scope.owner_slot(), Some(1));
    let child = &p.functions[scope.child_key()];
    let plan = p.continuation(scope.child_key()).unwrap();
    assert_eq!(
        plan.slots,
        [
            ResumeSlot::Task,
            ResumeSlot::RetainedArc,
            ResumeSlot::Channel
        ]
    );
    assert_eq!(plan.sites.len(), 1);
    assert!(plan.spills.is_empty());
    assert!(plan.unit_await.as_ref().unwrap().matches(&p, child, plan));

    let body = executable_body(&p, &p.functions[&key]).unwrap().unwrap();
    let (send, receiver, start, operand) = scope.handoff(body).unwrap();
    assert_eq!(p.async_scope_for_start(start.id), Some(scope));
    assert_eq!(scope.start_id(), start.id);
    assert_eq!(p.async_scope_for_send(send.id), Some(scope));
    assert!(p.async_scope_for_start(operand.id).is_none());
    assert!(matches!(&operand.kind, ExprKind::Ident(name) if name=="child"));
    assert!(scope.matches_delivery(send.id, receiver.id, start.id, operand.id));
    assert!(!scope.matches_delivery(send.id, receiver.id, start.id, start.id));
    assert!(!scope.matches_delivery(send.id, receiver.id, operand.id, operand.id));
    assert!(scope
        .handoff(executable_body(&p, child).unwrap().unwrap())
        .is_none());

    let (mut with, mut linked, mut calls, mut receives) = (None, None, 0, 0);
    for (i, res) in p.resolutions.iter().enumerate() {
        let id = i as ExprId;
        if p.is_async_driver_call(id, p.entry, "exercise_scope") {
            calls += 1;
        }
        if p.async_scope_for_receive(id).is_some() {
            receives += 1;
        }
        let Some(bound) = p.async_scope_for_launch(id) else {
            continue;
        };
        assert_eq!(bound, scope);
        let site = bound.launch(id).unwrap();
        assert!(scope.matches_launch(id, site.worker_ref()));
        assert!(
            matches!(&p.resolutions[site.worker_ref() as usize],Res::FnRef{module,name} if *module==p.entry && name=="parent")
        );
        let pair = (id, site.worker_ref());
        if let Some(token) = site.token() {
            assert!(matches!(res, Res::Builtin{name} if name=="Task.LaunchWith"));
            assert_eq!(p.types[token as usize], Type::Cancellation);
            assert!(matches!(p.resolutions[token as usize], Res::None));
            assert!(with.replace(pair).is_none());
        } else {
            assert!(matches!(res, Res::Builtin{name} if name=="Task.LaunchScoped"));
            assert!(linked.replace(pair).is_none());
        }
    }
    let (with, linked) = (with.unwrap(), linked.unwrap());
    assert!(!scope.matches_launch(with.0, linked.1));
    assert!(!scope.matches_launch(linked.0, with.1));
    assert_eq!((calls, receives), (3, 1));
    assert!(scope.launch(start.id).is_none());

    // C1's operand *is* the start. A C2 let must never acquire that
    // interpretation, even for an otherwise similar one-site projection.
    let direct = check(SCOPE_RACE).unwrap();
    let s1 = direct.async_scope_parent(&key).unwrap();
    let b1 = executable_body(&direct, &direct.functions[&key])
        .unwrap()
        .unwrap();
    let (s, r, a, o) = s1.handoff(b1).unwrap();
    assert_eq!(a.id, o.id);
    assert!(s1.matches_delivery(s.id, r.id, a.id, a.id));
    assert_eq!(s1.owner_slot(), None);
    assert!(scope.handoff(b1).is_none());
    assert!(s1.handoff(body).is_none());
}

#[test]
fn unit_scope_owner_checks_the_lexical_value_and_not_just_its_type() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for init in [
        "let owner = Arc.New(2147483647);",
        "let owner = Arc.New(2147483648);",
        "let owner: Arc<int> = Arc.New(77);",
    ] {
        let source = MODES.replace("let owner = Arc.New(77);", init);
        let p = check(&source).unwrap();
        let proof = p
            .async_scope_parent(&format!("m{}::parent", p.entry))
            .unwrap();
        assert!(proof.matches(&p));
    }
    // Two indistinguishable fresh payloads still denote distinct owners.
    let different = MODES
        .replace(
            "let owner = Arc.New(77);",
            "let other = Arc.New(77); let owner = Arc.New(77);",
        )
        .replace(
            "LaunchWith(token, parent, external, owner,",
            "LaunchWith(token, parent, external, other,",
        );
    let errors = check(&different).unwrap_err();
    assert!(errors
        .iter()
        .any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN")));
}

#[test]
fn unit_scope_rejects_substitution_or_duplicate_effect_before_observation() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old,new) in [
        ("let child = suspended", "var child = suspended"),
        ("children.Send(child);","children.Send(target);"),
        ("children.Send(child);","let copy = child; children.Send(copy);"),
        ("children.Send(child);","children.Send(child); children.Send(child);"),
        ("children.Send(child);","child.Join(); children.Send(child);"),
        ("LaunchWith(token,","LaunchWith(Cancel.Token(),"),
        ("LaunchWith(token,","LaunchWith(external,"),
        ("LaunchWith(token, parent, external, owner, out, children)", "LaunchWith(token, parent, external, owner, gate, children)"),
        ("LaunchWith(token, parent, external, owner, out, children)", "LaunchWith(token, parent, external, owner, out)"),
        ("LaunchWith(token, parent, external, owner, out, children)", "LaunchWith(token, parent, external, owner, children, out)"),
        ("let token = Cancel.Token();","let other = Cancel.Token(); let token = other;"),
        ("var scope = external;", "token.Cancel(); var scope = external;"),
        ("var scope = external;", "var scope = external; let alias = children;"),
        ("if mode == 2 {","if external.IsDone() {"),
        ("scope = Task.LaunchWith", "let another = Task.LaunchWith"),
        ("scope = Task.LaunchScoped", "scope = Task.Launch"),
        ("scope = Task.LaunchScoped", "scope = Task.LaunchWith(token, parent, external, owner, out, children); scope = Task.LaunchScoped"),
        ("let child = children.Receive();","scope.Cancel(); let child = children.Receive();"),
        ("let child = children.Receive();","let child = children.Receive(); if false { scope = external; }"),
        ("let child = children.Receive();","let child = children.Receive(); if false { children.Close(); }"),
        ("children: Channel<Task> = Channel.Create(1)","children: Channel<Task> = Channel.Create(2)"),
        ("let owner = Arc.New(77);","let origin = Arc.New(77); let owner = origin.Clone();"),
        ("Arc.New(77)", "Arc.New(77 as int16)"),
        ("Arc.New(77)", "Arc.New(77 as int32)"),
        ("let owner = Arc.New(77);", "let raw = 77; let owner = Arc.New(raw);"),
        ("let owner = Arc.New(77);", "let other = Arc.New(77); let owner = other;"),
        ("fn exercise_scope(","pub fn exercise_scope("),
        ("fn main() {","fn extra() { exercise_scope(0); } fn main() {"),
        ("fn main() {","fn extra() { let callback = parent; } fn main() {"),
        ("exercise_scope(0);","Task.Launch(exercise_scope, 0);"),
        ("exercise_scope(0);","if false { main(); } exercise_scope(0);"),
        ("exercise_scope(0);","let q: Channel<int> = Channel.Create(1); let t = Task.Launch(gated,q,q); let o = Arc.New(99); let bad = suspended(t,o,q); exercise_scope(0);"),
    ] {
        let changed=MODES.replacen(old,new,1);
        assert_ne!(changed,MODES);
        let errors=check(&changed).unwrap_err();
        assert!(errors.iter().any(|e|e.span.is_some() && e.code.as_deref()==Some("E_ASYNC_UNPROVEN")), "{new}: {errors:?}");
    }
}

const SCOPE_DRAIN: &str = include_str!("support/typed_unit_scope_drain.wang.txt");

#[test]
fn unit_scope_drain_owns_both_direct_edges_only_after_the_checked_ready_projection() {
    let checked = check(SCOPE_DRAIN);
    if !TYPED_ASYNC_ENABLED {
        assert!(checked.is_err());
        return;
    }
    let p = checked.unwrap();
    let scope = format!("m{}::drain_scope", p.entry);
    let d = p.async_drain_for(&scope).unwrap();
    assert!(d.matches(&p));
    assert!(!p.is_async_driver(&scope));
    assert!(p.async_scope_parent(&scope).is_none());
    assert_eq!(d.scope_key(), scope);
    assert_eq!(d.parent_key(), format!("m{}::drain_parent", p.entry));
    assert_eq!(d.leaf_key(), format!("m{}::drain_leaf", p.entry));
    for (key, id, mask) in [
        (d.parent_key(), d.parent_start(), 0x30000),
        (d.leaf_key(), d.leaf_start(), 0x10000),
    ] {
        let start = p.async_start(id).unwrap();
        assert_eq!(start.target, key);
        assert_eq!(start.result, AsyncOutput::Unit);
        assert_eq!(p.async_drain_for(key), Some(d));
        assert!(p.may_unwind_fallible_task(key));
        let plan = p.continuation(key).unwrap();
        assert_eq!(plan.sites.len(), 1);
        assert!(plan.spills.is_empty());
        assert_eq!(plan.packed_targets(), mask);
        assert_eq!(plan.packed_edges(), 0);
        let wait = plan.unit_site(ResumePc::FIRST).unwrap();
        assert!(wait.matches(&p, &p.functions[key], plan));
        assert_eq!(plan.sites[0].task_slot, 0);
        assert_eq!(plan.sites[0].edge, ResumeEdge::Stop);
        if key == d.parent_key() {
            assert_eq!(
                plan.slots,
                [ResumeSlot::Task, ResumeSlot::Task, ResumeSlot::Channel]
            );
            assert_eq!(wait.binding, "started");
            assert_eq!((wait.await_id, wait.operand), (d.await_id(), d.operand()));
        } else {
            assert_eq!(plan.slots, [ResumeSlot::Task]);
            assert_eq!(wait.binding, "target");
            assert_ne!(wait.await_id, d.await_id());
        }
    }
    let sites = [
        d.target_launch(),
        d.ready_receive(),
        d.launch(),
        d.parent_start(),
        d.leaf_start(),
        d.announce(),
        d.receive(),
    ];
    assert!(sites
        .iter()
        .enumerate()
        .all(|(i, id)| !sites[..i].contains(id)));
    for (i, _) in p.resolutions.iter().enumerate() {
        let id = i as ExprId;
        assert_eq!(p.async_drain_site(id), sites.contains(&id).then_some(d));
    }
    // Fresh coordinates and harmless tracing are allowed. No role
    // depends on a source filename, name, text marker or fixed ExprId.
    let observed = SCOPE_DRAIN
        .replace("drain_scope", "launch_owner")
        .replace("drain_parent", "handover")
        .replace("drain_leaf", "observer")
        .replace(
            "Task.LaunchScoped(",
            "Io.Println(\"armed\"); Task.LaunchScoped(",
        )
        .replace("scope drained nested frame", "other output");
    let linked = check(&observed).unwrap();
    let proof = linked
        .async_drain_for(&format!("m{}::launch_owner", linked.entry))
        .unwrap();
    assert!(proof.matches(&linked));
    assert_ne!(proof.launch(), d.launch());
    assert!(!d.matches(&linked));
    let modes = check(MODES).unwrap();
    assert!(!d.matches(&modes));
    assert!(modes
        .async_drain_for(&format!("m{}::parent", modes.entry))
        .is_none());
}

#[test]
fn unit_scope_drain_rejects_uncertified_roots_and_lost_signal_identity() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let rejected = |source: &str, label: &str| {
        assert_ne!(source, SCOPE_DRAIN);
        let diagnostics = check(source).unwrap_err();
        assert!(
            diagnostics
                .iter()
                .any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN") && e.span.is_some()),
            "{label}: {diagnostics:?}"
        );
    };
    for (old, new) in [
        ("Assert(started.Join());", "started.Join();"),
        (
            "Task.Launch(gated, ready, gate)",
            "Task.Launch(gated, gate, ready)",
        ),
        ("ready.Send(1);", "gate.Send(1);"),
        ("gate.Receive();", "ready.Receive();"),
        (
            "AssertEq(ready.Receive(), 1);",
            "AssertEq(gate.Receive(), 1);",
        ),
        (
            "Task.LaunchScoped(drain_scope, started, target, announced);",
            "drain_scope(started, target, announced);",
        ),
        (
            "drain_parent(started, target, announced);",
            "drain_parent(target, started, announced);",
        ),
        (
            "let outcome_ready = await started;",
            "let outcome_ready = await target;",
        ),
        (
            "TaskOutcome.Failed() => false",
            "TaskOutcome.Failed() => true",
        ),
        (
            "TaskOutcome.Cancelled() => false",
            "TaskOutcome.Cancelled() => true",
        ),
        ("if ready {", "if true {"),
        (
            "drain_leaf(target);",
            "drain_leaf(target); drain_leaf(target);",
        ),
        ("announced.TrySend(1);", "announced.TrySend(2);"),
        ("announced.TrySend(1);", "announced.Send(1);"),
        (
            "AssertEq(announced.Receive(), 1);",
            "AssertEq(ready.Receive(), 1);",
        ),
        ("gate.Send(1);", "announced.Send(1);"),
        ("gate.Send(1);", "gate.Send(1); if false { gate.Close(); }"),
        ("gate.Send(1);", "let extra = gate; gate.Send(1);"),
        ("gate.Send(1);", "gate.Send(1); drain_leaf(target);"),
        (
            "fn main() {",
            "fn extra() { let callback = drain_scope; } fn main() {",
        ),
        ("fn main() {", "fn unused() { main(); } fn main() {"),
        (
            "fn main() {",
            "fn unused() { Task.Launch(main); } fn main() {",
        ),
    ] {
        // Replace both projections for the polarity negatives, not just
        // one anonymous boolean in a nested match.
        rejected(&SCOPE_DRAIN.replace(old, new), new);
    }
    // A single-capture, single-PC worker cannot borrow the eight-PC
    // capacity route or start independently, even if its body is valid.
    let prefix = SCOPE_DRAIN.split_once("async fn drain_parent").unwrap().0;
    rejected(
        &format!("{prefix}fn main() {{ let t = Task.Launch(empty); drain_leaf(t); }}"),
        "unowned leaf",
    );
}

const SCOPE_FAILURE: &str = include_str!("support/typed_unit_scope_failure.wang.txt");

#[test]
fn unit_scope_failure_keeps_two_ordered_observers_and_a_private_root_call() {
    let checked = check(SCOPE_FAILURE);
    if !TYPED_ASYNC_ENABLED {
        assert!(checked.is_err());
        return;
    }
    let p = checked.unwrap();
    let key = |name: &str| format!("m{}::{name}", p.entry);
    let f = p.async_failure_for(&key("failure_tree")).unwrap();
    assert!(f.matches(&p));
    assert_eq!(f.driver_key(), key("exercise_failure"));
    assert!(p.is_async_driver(f.driver_key()));
    assert!(p.is_async_driver_call(f.driver_call(), p.entry, "exercise_failure"));
    assert!(!p.is_async_driver_call(f.launch(), p.entry, "exercise_failure"));
    assert!(p.async_failure_for(f.driver_key()).is_none());
    for name in [
        "failure_tree",
        "resumed_parent",
        "nested_panic",
        "unaffected",
    ] {
        assert_eq!(p.async_failure_for(&key(name)), Some(f));
        assert!(p.async_drain_for(&key(name)).is_none());
        assert!(!p.is_async_driver(&key(name)));
    }
    assert_eq!(f.scope_key(), key("failure_tree"));
    assert_eq!(f.parent_key(), key("resumed_parent"));
    assert_eq!(f.leaf_key(), key("nested_panic"));
    assert_eq!(f.sibling_key(), key("unaffected"));
    assert!(p.continuation(f.sibling_key()).is_none());
    assert!(p.async_start(f.sibling_launch()).is_none());
    let [a, b] = f.sends();
    let [x, y] = f.receivers();
    assert_ne!(x, y);
    assert!(f.matches_delivery(a, x, f.parent_start()));
    assert!(f.matches_delivery(b, y, f.sibling_launch()));
    assert!(!f.matches_delivery(a, x, f.sibling_launch()));
    assert!(!f.matches_delivery(b, x, f.sibling_launch()));
    assert!(!f.matches_delivery(b, y, f.parent_start()));
    let [branch, sibling] = f.receives();
    let sites = [
        f.target_launch(),
        f.ready_receive(),
        f.launch(),
        a,
        b,
        f.parent_start(),
        f.sibling_launch(),
        f.leaf_start(),
        branch,
        sibling,
        f.release(),
        f.sibling_release(),
    ];
    assert!(sites
        .iter()
        .enumerate()
        .all(|(i, id)| !sites[..i].contains(id)));
    for id in 0..p.resolutions.len() as ExprId {
        assert_eq!(p.async_failure_site(id), sites.contains(&id).then_some(f));
    }
    for (name, start, mask) in [
        (f.parent_key(), f.parent_start(), 0x30000),
        (f.leaf_key(), f.leaf_start(), 0x10000),
    ] {
        let launch = p.async_start(start).unwrap();
        assert_eq!(launch.target, name);
        assert_eq!(launch.result, AsyncOutput::Unit);
        let plan = p.continuation(name).unwrap();
        assert_eq!(plan.packed_targets(), mask);
        assert_eq!(plan.packed_edges(), 0);
        assert!(plan.spills.is_empty());
        assert_eq!(plan.sites.len(), 1);
        assert_eq!(plan.sites[0].task_slot, 0);
        let unit = plan.unit_site(ResumePc::FIRST).unwrap();
        assert!(unit.matches(&p, &p.functions[name], plan));
        if name == f.parent_key() {
            assert_eq!((unit.await_id, unit.operand), (f.await_id(), f.operand()));
            assert_eq!(plan.slots, [ResumeSlot::Task, ResumeSlot::Task]);
        } else {
            assert_ne!(unit.await_id, f.await_id());
            assert_eq!(plan.slots, [ResumeSlot::Task]);
        }
    }
    // Driver trace points used by controlled worker tests must not add
    // new roles or depend on the original names or fixed source IDs.
    let renamed = SCOPE_FAILURE
        .replace("exercise_failure", "drive_pair")
        .replace("failure_tree", "publish_pair")
        .replace("resumed_parent", "fork")
        .replace("unaffected", "independent")
        .replace("nested_panic", "fault")
        .replace("nested-resumable-fault", "other fault")
        .replace("let scope =", "Io.Println(\"armed\"); let scope =")
        .replace("let sibling =", "Io.Println(\"first\"); let sibling =")
        .replace(
            "siblings.Send(1);",
            "Io.Println(\"waiting\"); siblings.Send(1);",
        );
    let q = check(&renamed).unwrap();
    let updated = q.async_failure_for(&key("publish_pair")).unwrap();
    assert!(updated.matches(&q));
    assert_ne!(updated.launch(), f.launch());
    assert!(!f.matches(&q));
    assert!(!f.matches(&check(SCOPE_DRAIN).unwrap()));
}

#[test]
fn unit_scope_failure_rejects_order_capacity_linkage_and_driver_substitution() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        (
            "exercise_failure();",
            "exercise_failure(); exercise_failure();",
        ),
        ("exercise_failure();", "Task.Launch(exercise_failure);"),
        (
            "fn main() {",
            "fn other() { exercise_failure(); } fn main() {",
        ),
        (
            "fn main() {",
            "fn helper() { let escaped = unaffected; } fn main() {",
        ),
        (
            "fn main() {",
            "fn helper() { Task.Launch(main); } fn main() {",
        ),
        (
            "fn main() {",
            "fn helper() { let escaped = failure_tree; } fn main() {",
        ),
        ("Channel.Create(2)", "Channel.Create(1)"),
        ("Channel.Create(2)", "Channel.Create(3)"),
        ("let stable =", "let escaped = siblings; let stable ="),
        ("let stable =", "let escaped = children; let stable ="),
        (
            "stable, target, siblings, children",
            "stable, target, gate, children",
        ),
        (
            "resumed_parent(first, target)",
            "resumed_parent(target, first)",
        ),
        ("nested_panic(target);", "nested_panic(first);"),
        (
            "Panic(\"nested-resumable-fault\")",
            "Io.Println(\"nested-resumable-fault\")",
        ),
        (
            "Task.LaunchScoped(unaffected, siblings)",
            "Task.Launch(unaffected, siblings)",
        ),
        (
            "children.Send(resumed_parent(first, target));",
            "children.Send(resumed_parent(first, target)); children.Send(first);",
        ),
        (
            "children.Send(Task.LaunchScoped(unaffected, siblings));",
            "children.Send(first);",
        ),
        (
            "let branch = children.Receive();",
            "let branch = children.Receive(); children.Close();",
        ),
        ("let sibling = children.Receive();", "let sibling = branch;"),
        ("Assert(!branch.IsDone());", "Assert(!sibling.IsDone());"),
        ("gate.Send(1);", "siblings.Send(1);"),
        ("Assert(!branch.Join());", "Assert(branch.Join());"),
        (
            "Assert(!sibling.IsCancelled());",
            "Assert(!scope.IsCancelled());",
        ),
        ("siblings.Send(1);", "gate.Send(1);"),
        ("Assert(sibling.Join());", "Assert(scope.Join());"),
        ("Assert(!scope.Join());", "Assert(!sibling.Join());"),
        (
            "Assert(target.Join());",
            "Assert(target.Join()); if false { children.Close(); }",
        ),
    ] {
        let source = SCOPE_FAILURE.replacen(old, new, 1);
        assert_ne!(source, SCOPE_FAILURE);
        let errors = check(&source).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.span.is_some() && e.code.as_deref() == Some("E_ASYNC_UNPROVEN")),
            "{new}: {errors:?}"
        );
    }
}

const SCOPE_ANCESTOR: &str = include_str!("support/typed_unit_scope_ancestor.wang.txt");

#[test]
fn unit_scope_ancestor_keeps_one_wait_and_one_real_join_on_different_captures() {
    let checked = check(SCOPE_ANCESTOR);
    if !TYPED_ASYNC_ENABLED {
        assert!(
            checked.is_err(),
            "no synchronous fallback in the default dialect"
        );
        return;
    }
    let p = checked.unwrap();
    let key = |name: &str| format!("m{}::{name}", p.entry);
    let a = p.async_ancestor_for(&key("ancestor_parent")).unwrap();
    assert!(a.matches(&p));
    assert_eq!(a.driver_key(), key("exercise_ancestor"));
    assert!(p.is_async_driver_call(a.driver_call(), p.entry, "exercise_ancestor"));
    assert!(!p.is_async_driver_call(a.launch(), p.entry, "exercise_ancestor"));
    assert!(p.async_ancestor_for(a.driver_key()).is_none());
    assert_eq!(a.scope_key(), key("ancestor_parent"));
    assert_eq!(a.child_key(), key("constrained"));
    assert_eq!(p.async_ancestor_for(a.child_key()), Some(a));
    assert!(p.async_failure_for(a.scope_key()).is_none());
    assert!(p.async_drain_for(a.child_key()).is_none());
    assert!(p.async_scope_parent(a.scope_key()).is_none());
    let sites = [
        a.launch(),
        a.self_send(),
        a.self_receive(),
        a.send(),
        a.start(),
        a.receive(),
        a.join(),
        a.answer_receive(),
    ];
    assert!(sites
        .iter()
        .enumerate()
        .all(|(i, id)| !sites[..i].contains(id)));
    for id in 0..p.resolutions.len() as ExprId {
        assert_eq!(p.async_ancestor_site(id), sites.contains(&id).then_some(a));
    }
    let launch = p.async_start(a.start()).unwrap();
    assert_eq!(launch.target, a.child_key());
    assert_eq!(launch.result, AsyncOutput::Unit);
    let plan = p.continuation(a.child_key()).unwrap();
    assert_eq!(
        plan.slots,
        [ResumeSlot::Task, ResumeSlot::Task, ResumeSlot::Channel]
    );
    assert_eq!(plan.packed_targets(), 0x30000);
    assert_eq!(plan.packed_edges(), 0);
    assert!(plan.spills.is_empty());
    assert_eq!(plan.sites.len(), 1);
    assert_eq!(plan.sites[0].task_slot, 0);
    assert_eq!(plan.sites[0].edge, ResumeEdge::Stop);
    let unit = plan.unit_site(ResumePc::FIRST).unwrap();
    let worker = &p.functions[a.child_key()];
    assert!(unit.matches(&p, worker, plan));
    assert_eq!((unit.await_id, unit.operand), (a.await_id(), a.operand()));
    assert_eq!(unit.binding, worker.params[0].0);
    assert_ne!(a.await_id(), a.join());
    let body = executable_body(&p, worker).unwrap().unwrap();
    let Statement::Bind { init, .. } = &body.instructions[2].op else {
        panic!()
    };
    assert_eq!(init.id, a.join());
    assert!(matches!(&p.resolutions[init.id as usize], Res::Method {name} if name == "Join"));
    let ExprKind::Call { callee, args } = &init.kind else {
        panic!()
    };
    let ExprKind::Field { base, .. } = &callee.kind else {
        panic!()
    };
    assert!(args.is_empty());
    assert_eq!(base.id, a.join_receiver());
    assert!(matches!(&base.kind, ExprKind::Ident(n) if n == &worker.params[1].0));

    let shifted = SCOPE_ANCESTOR
        .replace("exercise_ancestor", "drive")
        .replace("ancestor_parent", "relay")
        .replace("constrained", "observe")
        .replace("let scope =", "Io.Println(\"launch\"); let scope =")
        .replace("let child =", "Io.Println(\"sent\"); let child =");
    let q = check(&shifted).unwrap();
    let fresh = q.async_ancestor_for(&key("observe")).unwrap();
    assert!(fresh.matches(&q));
    assert_ne!(fresh.launch(), a.launch());
    assert!(!a.matches(&q));
    assert!(!a.matches(&check(SCOPE_DRAIN).unwrap()));
}

#[test]
fn unit_scope_ancestor_rejects_only_proved_owner_await_at_exact_expression() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let typed = SCOPE_ANCESTOR.replace(
        "let b = ancestor.Join();",
        "let outcome_b = await ancestor; let b = match (outcome_b) { TaskOutcome.Ready() => true, TaskOutcome.Cancelled() => false, TaskOutcome.Failed() => false };",
    );
    let first = SCOPE_ANCESTOR.replace("await ready;", "await ancestor;");
    for (source, expression) in [
        (typed.clone(), "await ancestor"),
        (first, "await ancestor"),
        (
            format!("// 多字节前缀\n{}", typed.replace("ancestor", "owner")),
            "await owner",
        ),
    ] {
        let start = source.find(expression).unwrap();
        let errors = check(&source).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        let diagnostic = &errors[0];
        assert_eq!(
            diagnostic.code.as_deref(),
            Some("E_ASYNC_ANCESTOR"),
            "{errors:?}"
        );
        let span = diagnostic.span.unwrap();
        assert_eq!(span.start as usize, start);
        assert_eq!(span.end as usize, start + expression.len());
        let file = diagnostic.file.as_ref().unwrap();
        assert_eq!(
            &file.text[span.start as usize..span.end as usize],
            expression
        );
    }
    // The same operand spelling cannot establish ancestry if the owner
    // was never put into the private channel.
    let unproved = typed.replace("selves.Send(scope);", "selves.Send(stable);");
    let errors = check(&unproved).unwrap_err();
    assert!(
        errors
            .iter()
            .all(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN")),
        "{errors:?}"
    );
}

#[test]
fn unit_scope_ancestor_rejects_ambiguous_channels_wrong_join_and_forged_effects() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        (
            "exercise_ancestor();",
            "exercise_ancestor(); exercise_ancestor();",
        ),
        ("exercise_ancestor();", "Task.Launch(exercise_ancestor);"),
        (
            "fn main() {",
            "fn helper() { let escaped = ancestor_parent; } fn main() {",
        ),
        (
            "fn main() {",
            "fn helper() { Task.Launch(main); } fn main() {",
        ),
        ("Task.LaunchScoped(", "Task.Launch("),
        (
            "selves: Channel<Task> = Channel.Create(1)",
            "selves: Channel<Task> = Channel.Create(2)",
        ),
        (
            "children: Channel<Task> = Channel.Create(1)",
            "children: Channel<Task> = Channel.Create(2)",
        ),
        (
            "answer: Channel<int> = Channel.Create(1)",
            "answer: Channel<int> = Channel.Create(2)",
        ),
        (
            "stable, selves, children, answer",
            "stable, children, selves, answer",
        ),
        ("selves.Send(scope);", "children.Send(scope);"),
        ("selves.Send(scope);", "selves.Send(stable);"),
        ("selves.Send(scope);", "selves.Send(scope); selves.Close();"),
        (
            "let own = selves.Receive();",
            "let own = children.Receive();",
        ),
        ("let own =", "var own ="),
        ("ready, own, answer", "ready, ready, answer"),
        ("ready, own, answer", "own, ready, answer"),
        (
            "let child = children.Receive();",
            "let child = selves.Receive();",
        ),
        ("Assert(child.Join());", "Assert(scope.Join());"),
        ("let b = ancestor.Join();", "let b = ready.Join();"),
        ("let b = ancestor.Join();", "let b = ancestor.Await();"),
        ("let b = ancestor.Join();", "let b = false;"),
        (
            "let b = ancestor.Join();",
            "let b = ancestor.Join(); ancestor.Join();",
        ),
        (
            "TaskOutcome.Cancelled() => false",
            "TaskOutcome.Cancelled() => true",
        ),
        ("if a && !b", "if a || !b"),
        ("if a && !b", "if a && b"),
        ("answer.TrySend(1);", "answer.TrySend(0);"),
        ("answer.TrySend(0);", "answer.TrySend(1);"),
        (
            "answer.TrySend(0);",
            "answer.TrySend(0); answer.TrySend(0);",
        ),
    ] {
        let source = SCOPE_ANCESTOR.replacen(old, new, 1);
        assert_ne!(source, SCOPE_ANCESTOR);
        let errors = check(&source).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN") && e.span.is_some()),
            "{new}: {errors:?}"
        );
    }
}

const SELECT_ARC: &str = include_str!("support/typed_unit_branch.wang.txt");
const SELECT_TASKS: &str = include_str!("support/typed_unit_branch_workers.wang.txt");

#[test]
fn unit_select_diamond_keeps_truth_order_one_condition_and_only_root_spills() {
    for (src, name, owned) in [(SELECT_ARC, "run", true), (SELECT_TASKS, "branch", false)] {
        let checked = check(src);
        if !TYPED_ASYNC_ENABLED {
            assert!(checked.is_err(), "no synchronous branch fallback");
            continue;
        }
        let p = checked.unwrap();
        let key = format!("m{}::{name}", p.entry);
        let worker = &p.functions[&key];
        let plan = p.continuation(&key).unwrap();
        let unit = plan.unit_await.as_ref().unwrap();
        assert!(unit.matches(&p, worker, plan));
        assert_eq!(plan.packed_edges(), 0x80806);
        assert_eq!(plan.packed_targets(), if owned { 0x70024 } else { 0xf00e4 });
        let [first, left, right, last] = plan.sites.as_slice() else {
            panic!()
        };
        let branch = if owned { 4 } else { 2 };
        assert_eq!(
            first.edge,
            ResumeEdge::Select {
                branch,
                on_true: left.pc,
                on_false: right.pc
            }
        );
        assert_eq!(left.edge, ResumeEdge::Jump(last.pc));
        assert_eq!(right.edge, ResumeEdge::Jump(last.pc));
        assert_eq!(last.edge, ResumeEdge::Stop);
        assert_ne!(left.region, right.region);
        let body = executable_body(&p, worker).unwrap().unwrap();
        let condition = first.condition(body, branch).unwrap();
        assert!(matches!(&p.resolutions[condition.id as usize],Res::Fn{name,..} if name=="choose"));
        let mask = if owned { 7 } else { 1 };
        let mut ids = std::collections::BTreeSet::new();
        for (i, site) in plan.sites.iter().enumerate() {
            let proof = plan.unit_site(site.pc).unwrap();
            assert_eq!(site.pc.number(), i + 1);
            assert_eq!(site.task_slot, if owned && i == 3 { 0 } else { i });
            assert_eq!(site.region.depth(), usize::from(i == 1 || i == 2));
            assert_eq!(proof.binding, worker.params[site.task_slot].0);
            assert!(ids.insert(proof.await_id));
            assert!(ids.insert(proof.operand));
            assert_eq!(site.incoming_mask, if i == 0 { 0 } else { mask });
            assert_eq!(site.new_spill_mask, if i == 0 { mask } else { 0 });
            assert_eq!(site.outgoing_mask, mask);
            assert_eq!(site.writeback_mask, 0);
            let instructions = site.instructions(body).unwrap();
            assert_eq!(
                instructions.len(),
                if owned {
                    [4, 7, 6, 5][i]
                } else {
                    [2, 4, 4, 4][i]
                }
            );
            let Statement::Bind { init, .. } = &instructions[0].op else {
                panic!()
            };
            let Res::Compute { op } = p.resolutions[init.id as usize] else {
                panic!()
            };
            assert!(matches!(op.bind(init),Ok(Inputs::AwaitUnit(e)) if e.id==proof.operand));
        }
        let spills: Vec<_> = plan.spills.iter().map(|s| s.binding.as_str()).collect();
        assert_eq!(
            spills,
            if owned {
                vec!["initial", "held", "outer"]
            } else {
                vec!["initial"]
            }
        );
        assert!(plan
            .spills
            .iter()
            .all(|s| s.region.depth() == 0 && !s.mutable));
        assert!(p.may_unwind_fallible_task(&format!("m{}::choose", p.entry)));
        assert!(p.may_unwind_fallible_task(&format!("m{}::must", p.entry)));
        if owned {
            assert_eq!(plan.spills[1].ty, worker.params[3].1);
            assert!(p.may_unwind_fallible_task(&format!("m{}::check_arm", p.entry)));
            assert!(p.is_async_driver(&format!("m{}::drive", p.entry)));
            let count = (0..p.resolutions.len() as ExprId)
                .filter(|&id| p.is_async_driver_call(id, p.entry, "drive"))
                .count();
            assert_eq!(count, 4);
        } else {
            assert!(!p.is_async_driver(&format!("m{}::main", p.entry)));
        }
    }
}

#[test]
fn unit_select_diamond_rechecks_resolution_and_rejects_an_unproved_driver() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let shifted = format!(
        "fn noop() -> int {{ return 5; }}\n{}",
        SELECT_ARC
            .replace("drive", "drive_local")
            .replace("choose", "pick")
            .replace("run(", "explore(")
    );
    let p = check(&shifted).unwrap();
    let key = format!("m{}::explore", p.entry);
    let plan = p.continuation(&key).unwrap();
    assert!(plan
        .unit_await
        .as_ref()
        .unwrap()
        .matches(&p, &p.functions[&key], plan));
    assert!(p.is_async_driver(&format!("m{}::drive_local", p.entry)));
    for (src, old, new) in [
        (
            SELECT_ARC,
            "fn main() {",
            "fn bypass(){ drive(true,8); } fn main() {",
        ),
        (
            SELECT_ARC,
            "fn main() {",
            "fn hidden(){ let escaped = drive; } fn main() {",
        ),
        (
            SELECT_ARC,
            "fn main() {",
            "fn indirect(){ Task.Launch(main); } fn main() {",
        ),
        (
            SELECT_ARC,
            "drive(true, 13);",
            "Task.Launch(drive,true,13);",
        ),
        (
            SELECT_ARC,
            "let continuation = run",
            "let extra = run(a,left,right,owner); let continuation = run",
        ),
        (
            SELECT_TASKS,
            "let worker = branch",
            "let second = branch(a,l,r,z); let worker = branch",
        ),
        (
            SELECT_TASKS,
            "let worker = branch(a, l, r, z);",
            "let worker = a; branch(a,l,r,z);",
        ),
        (
            SELECT_TASKS,
            "fn main() {",
            "fn indirect(){ Task.Launch(main); } fn main() {",
        ),
    ] {
        reject_select(src, old, new);
    }
}

fn reject_select(src: &str, old: &str, new: &str) {
    let changed = src.replacen(old, new, 1);
    assert_ne!(changed, src);
    let errors = check(&changed).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.span.is_some() && e.code.as_deref() == Some("E_ASYNC_UNPROVEN")),
        "{new}: {errors:?}"
    );
}

#[test]
fn unit_select_diamond_refuses_wrong_projection_region_predicate_or_ownership() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (src, old, new) in [
        (SELECT_TASKS, "await left;", "await right;"),
        (SELECT_TASKS, "await right;", "await left;"),
        (SELECT_TASKS, "await last;", "await first;"),
        (SELECT_TASKS, "choose(initial)", "choose(!initial)"),
        (SELECT_TASKS, "choose(initial)", "!choose(initial)"),
        (SELECT_TASKS, "return selected;", "return !selected;"),
        (
            SELECT_TASKS,
            "TaskOutcome.Cancelled() => false",
            "TaskOutcome.Cancelled() => true",
        ),
        (
            SELECT_TASKS,
            "TaskOutcome.Ready() => true",
            "TaskOutcome.Ready() => false",
        ),
        (SELECT_TASKS, "must(ready);", "must(initial);"),
        (
            SELECT_TASKS,
            "let outcome_ready =",
            "Io.Println(\"early\"); let outcome_ready =",
        ),
        (
            SELECT_TASKS,
            "let outcome_finish =",
            "Io.Println(\"gap\"); let outcome_finish =",
        ),
        (SELECT_TASKS, "must(finish);", "if finish { must(finish); }"),
        (
            SELECT_ARC,
            "choose(initial, outer)",
            "choose(initial, held.Get())",
        ),
        (
            SELECT_ARC,
            "choose(initial, outer)",
            "choose(initial, outer+0)",
        ),
        (SELECT_ARC, "value == 0", "value != 0"),
        (SELECT_ARC, "let held = owner.Clone();", "let held = owner;"),
        (
            SELECT_ARC,
            "let lexical = held.Clone();",
            "let lexical = owner.Clone();",
        ),
        (SELECT_ARC, "check_arm(lexical.Get());", "check_arm(outer);"),
        (
            SELECT_ARC,
            "must(lexical.Get() == outer);",
            "must(held.Get() == outer);",
        ),
        (
            SELECT_ARC,
            "let outcome_joined = await first;",
            "let outcome_joined = await right;",
        ),
        (
            SELECT_ARC,
            "must(joined == initial);",
            "must(joined != initial);",
        ),
    ] {
        reject_select(src, old, new);
    }
    // A scalar observer can ordinarily project int32; not this exact
    // predicate and lexical-merge protocol, even with a bool check after it.
    let start = SELECT_TASKS.find("let finish = match").unwrap();
    let end = SELECT_TASKS.find("must(finish);").unwrap() + "must(finish);".len();
    reject_select(SELECT_TASKS,&SELECT_TASKS[start..end],
        "let finish:int32 = match (outcome_finish) { TaskOutcome.Ready() => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3 }; must(finish == 1);");
}

const SELECT_SCOPE: &str = include_str!("support/typed_unit_branch_scope_race.wang.txt");

#[test]
fn unit_select_scope_requires_seed_acknowledgement_and_one_ready_selected_arm() {
    let checked = check(SELECT_SCOPE);
    if !TYPED_ASYNC_ENABLED {
        assert!(
            checked.is_err(),
            "default must not evaluate a scoped child inline"
        );
        return;
    }
    let p = checked.unwrap();
    let child = format!("m{}::branch", p.entry);
    let owner = format!("m{}::parent", p.entry);
    let proof = p.async_select_scope_for(&child).unwrap();
    assert_eq!(proof.scope_key(), owner);
    assert_eq!(proof.child_key(), child);
    assert_eq!(p.async_select_scope_for(&owner), Some(proof));
    assert!(proof.matches(&p));
    assert!(proof.matches_delivery(proof.send(), proof.receiver(), proof.start()));
    assert!(!proof.matches_delivery(proof.seed(), proof.receiver(), proof.start()));
    assert!(!proof.matches_delivery(proof.send(), proof.receiver(), proof.seed_operand()));
    assert_ne!(proof.take_seed(), proof.receive());
    assert_ne!(proof.ack_receive(), proof.marker_receive());
    assert!(p.async_scope_parent(&owner).is_none());
    assert!(p.async_scope_for_start(proof.start()).is_none());
    assert!(!p.is_async_driver(&owner));
    assert_eq!(p.async_start(proof.start()).unwrap().target, child);
    let plan = p.continuation(&child).unwrap();
    assert_eq!(plan.packed_edges(), 0x80806);
    assert_eq!(plan.packed_targets(), 0x70024);
    assert_eq!(
        plan.slots,
        [
            ResumeSlot::Task,
            ResumeSlot::Task,
            ResumeSlot::Task,
            ResumeSlot::Channel
        ]
    );
    let [first, left, right, last] = plan.sites.as_slice() else {
        panic!()
    };
    assert_eq!(
        first.edge,
        ResumeEdge::Select {
            branch: 3,
            on_true: left.pc,
            on_false: right.pc
        }
    );
    assert_eq!(left.edge, ResumeEdge::Jump(last.pc));
    assert_eq!(right.edge, ResumeEdge::Jump(last.pc));
    assert_eq!(last.edge, ResumeEdge::Stop);
    let [flag] = plan.spills.as_slice() else {
        panic!()
    };
    assert_eq!(flag.ty, Type::Bool);
    assert_eq!(flag.binding, "choice");
    let body = executable_body(&p, &p.functions[&child]).unwrap().unwrap();
    assert!(
        matches!(&first.condition(body,3).unwrap().kind,ExprKind::Ident(name) if name=="choice")
    );
    for (i, site) in plan.sites.iter().enumerate() {
        assert_eq!(site.task_slot, [0, 1, 2, 0][i]);
        assert_eq!(site.incoming_mask, if i == 0 { 0 } else { 1 });
        assert_eq!(site.new_spill_mask, if i == 0 { 1 } else { 0 });
        assert_eq!(site.outgoing_mask, 1);
        assert_eq!(site.writeback_mask, 0);
        assert_eq!(site.instructions(body).unwrap().len(), 3);
    }
    let shifted = format!(
        "fn spare() -> int {{ return 3; }}\n{}",
        SELECT_SCOPE
            .replace("parent", "relay")
            .replace("branch", "observe")
            .replace("children", "wire")
            .replace("let waiting =", "Io.Println(\"handoff\"); let waiting =")
    );
    let next = check(&shifted).unwrap();
    let regenerated = next
        .async_select_scope_for(&format!("m{}::relay", next.entry))
        .unwrap();
    assert!(regenerated.matches(&next));
    assert!(!proof.matches(&next));
    assert_ne!(proof.launch(), regenerated.launch());
    let standalone = check(SELECT_ARC).unwrap();
    let arc = standalone
        .continuation(&format!("m{}::run", standalone.entry))
        .unwrap();
    assert_eq!(arc.packed_targets(), plan.packed_targets());
    assert_eq!(arc.packed_edges(), plan.packed_edges());
    assert!(!proof.matches(&standalone));
}

#[test]
fn unit_select_scope_refuses_crossed_observers_and_unproved_gate_ownership() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let source = SELECT_SCOPE.replace('\r', "");
    for (old,new) in [
        ("0..100","0..2"),
        ("i % 2 == 0","i % 2 == 1"),
        ("children: Channel<Task> = Channel.Create(1)","children: Channel<Task> = Channel.Create(2)"),
        ("children.Send(r);","children.Send(l);"),
        ("children.Send(r);","let alias = children; alias.Send(r);"),
        ("children.Send(r);","children.Send(r); children.Close();"),
        ("Task.Launch(gated, ready, gl)","Task.Launch(gated, ready, gr)"),
        ("ready.Receive();","ready.Receive(); ready.Receive();"),
        ("Task.LaunchScoped(parent","Task.Launch(parent"),
        ("parent, a, l, children, out","parent, l, a, children, out"),
        ("let right = pipe.Receive();","let right = first;"),
        ("branch(first, left, right, out)","branch(first, left, left, out)"),
        ("out.Send(10);","out.Send(9);"),
        ("pipe.Send(branch(first, left, right, out));\n    out.Send(10);","out.Send(10); pipe.Send(branch(first, left, right, out));"),
        ("AssertEq(out.Receive(), 10);\n        let waiting = children.Receive();","let waiting = children.Receive(); AssertEq(out.Receive(), 10);"),
        ("let waiting = children.Receive();","let waiting = children.Receive(); let another = branch(a,l,r,out);"),
        ("var selected = gl;","var selected = gr;"),
        ("if !take_left { selected = gr; }","if take_left { selected = gr; }"),
        ("Task.Launch(release, fire, selected)","Task.Launch(release, fire, gl)"),
        ("let accepted = scope.Cancel();","let accepted = waiting.Cancel();"),
        ("Assert(!r.IsDone());","Assert(!l.IsDone());"),
        ("Assert(l.Join());","Assert(r.Join());"),
        ("fn main() {","fn dead() { Task.Launch(main); } fn main() {"),
        ("fn main() {","fn hidden(a:Task,b:Task,c:Channel<Task>,d:Channel<int>) { Task.LaunchScoped(parent,a,b,c,d); } fn main() {"),
    ]{reject_select(&source,old,new)}
}

#[test]
fn unit_select_scope_refuses_changed_marker_order_bool_role_and_loser_effect() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        ("if choice {", "if !choice {"),
        (
            "TaskOutcome.Failed() => false",
            "TaskOutcome.Failed() => true",
        ),
        (
            "TaskOutcome.Cancelled() => false",
            "TaskOutcome.Cancelled() => true",
        ),
        (
            "let outcome_done = await first;",
            "let outcome_done = await left;",
        ),
        ("await left;", "await right;"),
        ("out.TrySend(1);", "out.TrySend(2);"),
        ("arm(ready, out, -2);", "arm(ready, out, 2);"),
        ("arm(ready, out, 2);", "arm(choice, out, 2);"),
        ("arm(ready, out, 2);", "arm(ready, out, 1 + 1);"),
        ("if !ready {", "if ready {"),
        ("out.TrySend(marker);", "out.TrySend(2);"),
        ("out.TrySend(3);", "out.TrySend(3); out.TrySend(3);"),
        (
            "AssertEq(out.Receive(), -2);",
            "AssertEq(out.Receive(), 2);",
        ),
        ("gr.Send(1);", "gl.Send(1);"),
    ] {
        reject_select(SELECT_SCOPE, old, new)
    }
}

const SERIAL_ARC: &str = include_str!("support/typed_unit_graph.wang.txt");
const SERIAL_TASKS: &str = include_str!("support/typed_unit_graph_workers.wang.txt");

#[test]
fn unit_select_graph_keeps_two_real_conditions_and_checked_merged_spills() {
    for (src, name, owned) in [(SERIAL_ARC, "chain", true), (SERIAL_TASKS, "graph", false)] {
        let checked = check(src);
        if !TYPED_ASYNC_ENABLED {
            assert!(
                checked.is_err(),
                "typed graph must not silently run synchronously"
            );
            continue;
        }
        let p = checked.unwrap();
        let key = format!("m{}::{name}", p.entry);
        let f = &p.functions[&key];
        let plan = p.continuation(&key).unwrap();
        let body = executable_body(&p, f).unwrap().unwrap();
        assert!(plan.unit_await.as_ref().unwrap().matches(&p, f, plan));
        assert_eq!(plan.packed_targets(), if owned { 0x70924 } else { 0xf3924 });
        assert_eq!(
            plan.packed_edges(),
            if owned {
                0x0080404030080806
            } else {
                0x0000404030080806
            }
        );
        let expected: &[(&str, usize, i64, i64)] = if owned {
            &[
                ("a", 0, 0, 7),
                ("selected", 1, 7, 0),
                ("selected", 2, 7, 0),
                ("b", 0, 7, 56),
                ("selected", 1, 63, 0),
                ("selected", 2, 63, 0),
                ("c", 0, 63, 64),
                ("d", 0, 127, 0),
            ]
        } else {
            &[
                ("a", 0, 0, 1),
                ("ready", 1, 1, 0),
                ("ready", 2, 1, 0),
                ("b", 0, 1, 2),
                ("ready", 1, 3, 0),
                ("ready", 2, 3, 0),
                ("c", 3, 3, 0),
            ]
        };
        assert_eq!(plan.sites.len(), expected.len());
        let mut distinct = std::collections::BTreeSet::new();
        for (idx, (site, &(name, slot, live, added))) in plan.sites.iter().zip(expected).enumerate()
        {
            let u = plan.unit_site(site.pc).unwrap();
            assert_eq!(site.pc.number(), idx + 1);
            assert_eq!(site.task_slot, slot);
            assert_eq!(u.binding, f.params[slot].0);
            assert!(distinct.insert(u.await_id) && distinct.insert(u.operand));
            assert_eq!(site.incoming_mask, live);
            assert_eq!(site.new_spill_mask, added);
            assert_eq!(site.outgoing_mask, live | added);
            assert_eq!(site.writeback_mask, 0);
            let step = site.instructions(body).unwrap();
            assert!(matches!(&step[1].op,Statement::Bind{name:actual,..} if actual==name));
            let edge = match idx {
                0 | 3 => {
                    let branch = if owned { [4, 9] } else { [2, 5] };
                    let ordinal = branch[idx / 3];
                    let condition = site.condition(body, ordinal).unwrap();
                    let ExprKind::Call { args, .. } = &condition.kind else {
                        panic!()
                    };
                    assert_eq!(matches!(args[0].kind, ExprKind::Unary { .. }), idx == 3);
                    ResumeEdge::Select {
                        branch: ordinal,
                        on_true: plan.sites[idx + 1].pc,
                        on_false: plan.sites[idx + 2].pc,
                    }
                }
                1 | 2 => ResumeEdge::Jump(plan.sites[3].pc),
                4 | 5 => ResumeEdge::Jump(plan.sites[6].pc),
                6 if owned => ResumeEdge::Jump(plan.sites[7].pc),
                _ => ResumeEdge::Stop,
            };
            assert_eq!(site.edge, edge);
        }
        let names: Vec<_> = plan.spills.iter().map(|s| s.binding.as_str()).collect();
        if owned {
            assert_eq!(
                names,
                ["a", "held", "value", "b", "another", "subtotal", "c"]
            );
            assert_eq!(plan.spills[1].ty, f.params[3].1);
            assert_eq!(plan.spills[4].ty, f.params[3].1);
            assert_eq!(
                (0..p.resolutions.len() as ExprId)
                    .filter(|&id| p.is_async_driver_call(id, p.entry, "drive"))
                    .count(),
                3
            );
        } else {
            assert_eq!(names, ["a", "b"]);
        }
        assert!(p.async_select_scope_for(&key).is_none());
        assert_eq!(
            (0..p.resolutions.len() as ExprId)
                .filter(|&id| p.async_start(id).is_some())
                .count(),
            1
        );
    }
}

#[test]
fn unit_select_graph_preserves_phase_order_and_real_short_circuits() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let renamed = format!(
        "fn spare()->int {{return 4;}}\n{}",
        SERIAL_ARC
            .replace("predicate", "decide")
            .replace("chain", "two_steps")
            .replace("drive", "call_steps")
    );
    let p = check(&renamed).unwrap();
    assert!(p.is_async_driver(&format!("m{}::call_steps", p.entry)));
    for (old, new) in [
        ("predicate(a, 10, value)", "predicate(a, 20, value)"),
        ("predicate(!b, 20, value)", "predicate(!a, 20, value)"),
        ("predicate(!b, 20, value)", "predicate(b, 20, value)"),
        ("predicate(!b, 20, value)", "predicate(!b, 20, subtotal)"),
        ("marker == 20 && cargo == -7", "marker == 20 || cargo == -7"),
        ("marker == 20 && cargo == -7", "cargo == -7 && marker == 20"),
        (
            "let another = owner.Clone();",
            "let another = held.Clone();",
        ),
        ("let local = another.Clone();", "let local = held.Clone();"),
        ("held.Get() + another.Get()", "held.Get() + held.Get()"),
        (
            "selected && local.Get() == value",
            "local.Get() == value && selected",
        ),
        ("a == b && b == c && c == d", "a == b && (b == c && c == d)"),
        ("a == b && b == c && c == d", "a == b && a == c && c == d"),
        ("Io.Println(22);", "Io.Println(21);"),
        ("Io.Println(subtotal);", "Io.Println(value);"),
        (
            "let outcome_d = await first;",
            "let outcome_d = await right;",
        ),
        (
            "let outcome_c = await first;",
            "let gap=await first; let outcome_c = await first;",
        ),
        (
            "TaskOutcome.Cancelled() => false",
            "TaskOutcome.Cancelled() => true",
        ),
        ("drive(true, 41);", "for i in 0..3 { drive(true,41); }"),
        ("fn main() {", "fn hidden(){drive(true,41);} fn main() {"),
        (
            "let worker = chain(",
            "let extra=chain(a,l,r,owner); let worker = chain(",
        ),
    ] {
        reject_select(SERIAL_ARC, old, new)
    }
}

#[test]
fn unit_select_graph_rejects_reused_choice_wrong_arm_or_missing_final_wait() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        ("choose_second(!b)", "choose_first(!b)"),
        ("choose_second(!b)", "choose_second(!a)"),
        ("choose_first(a)", "choose_first(!a)"),
        (
            "let outcome_b = await first;",
            "let outcome_b = await left;",
        ),
        (
            "let outcome_c = await last;",
            "let outcome_c = await first;",
        ),
        ("must(ready);", "must(a);"),
        ("must(c);", "must(b);"),
        (
            "let outcome_b = await first;",
            "Io.Println(8); let outcome_b = await first;",
        ),
        (
            "let outcome_c = await last;",
            "Io.Println(9); let outcome_c = await last;",
        ),
        (
            "let worker = graph(",
            "let extra=graph(a,l,r,z); let worker = graph(",
        ),
        (
            "let worker = graph(a, l, r, z);",
            "let worker=a; graph(a,l,r,z);",
        ),
        (
            "fn main() {",
            "fn detached(){Task.Launch(main);} fn main() {",
        ),
    ] {
        reject_select(SERIAL_TASKS, old, new)
    }
}

const NESTED_ARC: &str = include_str!("support/typed_unit_nested_graph.wang.txt");
const NESTED_TASKS: &str = include_str!("support/typed_unit_nested_workers.wang.txt");

#[test]
fn unit_select_nested_keeps_both_truth_orders_and_sparse_lexical_retirement() {
    use wang_core::types::{FloatTy, IntTy};
    for (src, owned) in [(NESTED_ARC, true), (NESTED_TASKS, false)] {
        let checked = check(src);
        if !TYPED_ASYNC_ENABLED {
            assert!(checked.is_err());
            continue;
        }
        let p = checked.unwrap();
        let key = format!("m{}::nested", p.entry);
        let worker = &p.functions[&key];
        let body = executable_body(&p, worker).unwrap().unwrap();
        let plan = p.continuation(&key).unwrap();
        assert!(plan.unit_await.as_ref().unwrap().matches(&p, worker, plan));
        assert_eq!(
            (plan.packed_targets(), plan.packed_edges()),
            if owned {
                (0x70a24, 0x0080404010100c22)
            } else {
                (0xf0b24, 0x0000404010100c22)
            }
        );
        let expected: &[(usize, i64, i64, i64, usize)] = if owned {
            &[
                (0, 0, 7, 7, 4),
                (1, 7, 56, 63, 4),
                (2, 63, 0, 63, 8),
                (0, 63, 0, 63, 6),
                (2, 63, 0, 7, 5),
                (2, 7, 0, 7, 5),
                (0, 7, 64, 71, 2),
                (0, 71, 0, 71, 4),
            ]
        } else {
            &[
                (0, 0, 1, 1, 2),
                (1, 1, 6, 7, 3),
                (2, 7, 0, 7, 4),
                (0, 7, 0, 7, 3),
                (3, 7, 0, 1, 3),
                (2, 1, 0, 1, 3),
                (0, 1, 0, 1, 4),
            ]
        };
        assert_eq!(plan.sites.len(), expected.len());
        let mut ids = std::collections::BTreeSet::new();
        for (i, (site, &(slot, before, added, after, len))) in
            plan.sites.iter().zip(expected).enumerate()
        {
            assert_eq!(site.pc.number(), i + 1);
            assert_eq!(site.region.depth(), [0, 1, 2, 2, 1, 1, 0, 0][i]);
            assert_eq!(site.task_slot, slot);
            assert_eq!(
                (
                    site.incoming_mask,
                    site.new_spill_mask,
                    site.writeback_mask,
                    site.outgoing_mask
                ),
                (before, added, 0, after)
            );
            let unit = plan.unit_site(site.pc).unwrap();
            assert_eq!(unit.binding, worker.params[slot].0);
            assert!(ids.insert(unit.await_id) && ids.insert(unit.operand));
            assert_eq!(site.instructions(body).unwrap().len(), len);
            let expected_edge = match i {
                0 | 1 => {
                    let branch = if owned { 4 } else { [2, 3][i] };
                    let condition = site.condition(body, branch).unwrap();
                    assert!(ids.insert(condition.id));
                    ResumeEdge::Select {
                        branch,
                        on_true: plan.sites[i + 1].pc,
                        on_false: plan.sites[if i == 0 { 5 } else { 3 }].pc,
                    }
                }
                2 | 3 => ResumeEdge::Jump(plan.sites[4].pc),
                4 | 5 => ResumeEdge::Jump(plan.sites[6].pc),
                6 if owned => ResumeEdge::Jump(plan.sites[7].pc),
                _ => ResumeEdge::Stop,
            };
            assert_eq!(site.edge, expected_edge);
        }
        let spills = plan
            .spills
            .iter()
            .map(|s| (s.binding.as_str(), s.region.depth()))
            .collect::<Vec<_>>();
        if owned {
            assert_eq!(
                spills,
                [
                    ("a", 0),
                    ("held", 0),
                    ("value", 0),
                    ("b", 1),
                    ("value", 1),
                    ("scale", 1),
                    ("joined", 0)
                ]
            );
            assert_eq!(plan.spills[1].ty, worker.params[3].1);
            for slot in [2, 4] {
                assert_eq!(plan.spills[slot].ty, Type::Int(IntTy::I64));
            }
            assert_eq!(plan.spills[5].ty, Type::Float(FloatTy::F64));
            assert_eq!(
                (0..p.resolutions.len() as ExprId)
                    .filter(|&id| p.is_async_driver_call(id, p.entry, "drive"))
                    .count(),
                5
            );
        } else {
            assert_eq!(spills, [("a", 0), ("b", 1), ("local", 1)]);
            assert_eq!(plan.spills[2].ty, Type::Int(IntTy::I32));
        }
        assert_eq!(
            (0..p.resolutions.len() as ExprId)
                .filter(|&id| p.async_start(id).is_some())
                .count(),
            1
        );
        assert!(p.async_select_scope_for(&key).is_none());
        assert!(plan.spills.iter().all(|s| !s.mutable));
    }
}

#[test]
fn unit_select_nested_refuses_wrong_owner_shadow_or_failed_helper_path() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let renamed = format!(
        "fn spare(){{}}\n{}",
        NESTED_ARC
            .replace("value", "payload_value")
            .replace("nested(", "resuming(")
            .replace("drive(", "relay(")
    );
    let p = check(&renamed).unwrap();
    assert!(p.is_async_driver(&format!("m{}::relay", p.entry)));
    for (old, new) in [
        ("decide(a, 10, value)", "decide(a, 10, held.Get())"),
        ("decide(b, 20, held.Get())", "decide(a, 20, held.Get())"),
        ("decide(b, 20, held.Get())", "decide(b, 20, value)"),
        (
            "marker == 20 && payload == -5",
            "payload == -5 && marker == 20",
        ),
        ("payload == -5", "payload == -7"),
        ("value == -7", "value == -5"),
        ("let value = 100 + value;", "let shifted = 100 + value;"),
        ("100 + value", "100 + held.Get()"),
        ("1000 + value", "value + 1000"),
        ("let scale = 1.5;", "let scale = 1.25;"),
        (
            "let scale = 1.5;",
            "let hidden = held.Clone(); let scale = 1.5;",
        ),
        ("yes && scale > 1.0", "scale > 1.0 && yes"),
        ("use_inner(ephemeral.Get());", "use_inner(held.Get());"),
        ("value + 2000", "2000 + value"),
        ("converged && scale > 1.0", "b && scale > 1.0"),
        (
            "let outcome_converged = await other;",
            "let outcome_converged = await middle;",
        ),
        (
            "let outcome_joined = await first;",
            "let outcome_joined = await other;",
        ),
        ("final == joined", "final == a"),
        (
            "TaskOutcome.Failed() => false",
            "TaskOutcome.Failed() => true",
        ),
        (
            "let worker = nested(",
            "let extra = nested(a,b,c,owner); let worker = nested(",
        ),
        (
            "drive(true, true, 5);",
            "for i in 0..1 { drive(true,true,5); }",
        ),
        (
            "fn main() {",
            "fn indirect(){drive(true,true,5);} fn main() {",
        ),
    ] {
        reject_select(NESTED_ARC, old, new);
    }
    let altered = NESTED_ARC
        .replace("if inner", "if outer")
        .replace("drive(true, true,", "drive(true,")
        .replace("drive(true, false,", "drive(true,")
        .replace("drive(false, true,", "drive(false,");
    reject_select(&altered, "outer: bool, inner: bool", "outer: bool");
}

#[test]
fn unit_select_nested_refuses_unchecked_inner_wait_and_fallthrough() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        ("decide(a, 1)", "decide(a, 2)"),
        ("decide(b, 2)", "decide(!b, 2)"),
        ("phase == 1", "phase == 2"),
        ("let local = 23;", "let local = 24;"),
        ("must(c && local == 23);", "must(b && local == 23);"),
        (
            "Panic(\"wrong nested arm\")",
            "Io.Println(\"wrong nested arm\")",
        ),
        (
            "Panic(\"wrong outer arm\")",
            "Io.Println(\"wrong outer arm\")",
        ),
        (
            "let outcome_c = await first;",
            "let outcome_c = await inner;",
        ),
        (
            "let outcome_joined = await merge;",
            "let outcome_joined = await outer;",
        ),
        (
            "let outcome_joined = await merge;",
            "Io.Println(1); let outcome_joined = await merge;",
        ),
        (
            "let outcome_z = await first;",
            "Io.Println(2); let outcome_z = await first;",
        ),
        (
            "TaskOutcome.Cancelled() => false",
            "TaskOutcome.Cancelled() => true",
        ),
        (
            "let worker = nested(a, b, c, d);",
            "let worker = a; nested(a,b,c,d);",
        ),
        (
            "fn main() {",
            "fn detached(){Task.Launch(main);} fn main() {",
        ),
    ] {
        reject_select(NESTED_TASKS, old, new);
    }
}

const RANGE_COUNTED: &str = include_str!("support/typed_unit_counted_loop.wang.txt");
const RANGE_GUARDED: &str = include_str!("support/typed_unit_guarded_break.wang.txt");

#[test]
fn unit_range_authenticates_three_sites_one_counter_and_exact_loop_id() {
    use wang_core::types::IntTy;
    for (source, name, trips, ordinal, guard, driver_calls) in [
        (RANGE_COUNTED, "counted", 8, 5, None, 2),
        (RANGE_GUARDED, "work", 4, 4, Some(3), 4),
    ] {
        let checked = check(source);
        if !TYPED_ASYNC_ENABLED {
            assert!(checked.is_err());
            continue;
        }
        let p = checked.unwrap();
        let key = format!("m{}::{name}", p.entry);
        let worker = &p.functions[&key];
        let body = executable_body(&p, worker).unwrap().unwrap();
        let plan = p.continuation(&key).unwrap();
        assert!(plan.unit_await.as_ref().unwrap().matches(&p, worker, plan));
        assert_eq!(
            (plan.packed_targets(), plan.packed_edges()),
            ((trips << 20) | 0x70024, 0x602)
        );
        assert_eq!(
            plan.slots,
            [
                ResumeSlot::Task,
                ResumeSlot::Task,
                ResumeSlot::Task,
                ResumeSlot::RetainedArc
            ]
        );
        let [first, repeat, last] = plan.sites.as_slice() else {
            panic!()
        };
        let counter = plan.counted_loop.as_ref().unwrap();
        assert_eq!(
            (
                counter.initializer,
                counter.slot,
                counter.trips,
                counter.break_at
            ),
            (first.pc, 0, trips, guard)
        );
        assert_eq!(first.edge, ResumeEdge::Jump(repeat.pc));
        assert_eq!(
            repeat.edge,
            ResumeEdge::Repeat {
                again: repeat.pc,
                exit: last.pc
            }
        );
        assert_eq!(last.edge, ResumeEdge::Stop);
        let Statement::Range {
            id,
            binding,
            bounds,
            ..
        } = &body.instructions[ordinal].op
        else {
            panic!()
        };
        assert!(matches!(bounds.start.kind, ExprKind::Int(0)));
        assert!(matches!(bounds.end.kind,ExprKind::Int(n) if n==trips));
        assert_eq!(repeat.loop_break_target(body, 3), guard.map(|_| *id));
        assert_eq!(repeat.loop_break_target(body, 2), None);
        let [index, start, held, root] = plan.spills.as_slice() else {
            panic!()
        };
        assert_eq!((&index.binding, &root.binding), (binding, binding));
        assert_eq!(index.region, repeat.region);
        assert_eq!(index.ty, Type::Int(IntTy::I32));
        assert_eq!(root.ty, Type::Int(IntTy::I64));
        assert_eq!(start.ty, Type::Bool);
        assert_eq!(held.ty, worker.params[3].1);
        assert!(plan.spills[1..].iter().all(|v| v.region.depth() == 0));
        assert!(plan.spills.iter().all(|v| !v.mutable));
        let mut ids = std::collections::BTreeSet::new();
        for (i, s) in plan.sites.iter().enumerate() {
            let u = plan.unit_site(s.pc).unwrap();
            assert_eq!(s.pc.number(), i + 1);
            assert_eq!(s.task_slot, i);
            assert_eq!(u.binding, worker.params[i].0);
            assert!(ids.insert(u.await_id) && ids.insert(u.operand));
            assert!(s.alternate_task.is_none());
            assert_eq!(s.region.depth(), usize::from(i == 1));
            assert_eq!(
                (
                    s.incoming_mask,
                    s.new_spill_mask,
                    s.writeback_mask,
                    s.outgoing_mask
                ),
                [(0, 15, 0, 15), (15, 0, 0, 14), (14, 0, 0, 14)][i]
            );
            assert_eq!(
                s.instructions(body).unwrap().len(),
                [ordinal, if guard.is_some() { 5 } else { 4 }, 4][i]
            );
        }
        let calls = 0..p.resolutions.len() as ExprId;
        assert_eq!(
            calls
                .clone()
                .filter(|&id| p.is_async_driver_call(id, p.entry, "drive"))
                .count(),
            driver_calls
        );
        assert_eq!(calls.filter(|&id| p.async_start(id).is_some()).count(), 1);
    }
}

#[test]
fn unit_range_is_structural_across_boundaries_and_distinct_symbol_tables() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (source, old, name) in [
        (RANGE_COUNTED, "0..8", "counted"),
        (RANGE_GUARDED, "0..4", "work"),
    ] {
        let shifted = format!(
            "fn spare() {{}}\n{}",
            source
                .replace(&format!("{name}("), "run_epoch(")
                .replace("observe(", "report(")
                .replace("drive(", "entry_point(")
                .replace("index", "cursor")
                .replace("should_break", "stop_now")
                .replace("payload < 0", "payload < 1")
                .replace("limit == -9", "limit == -6")
                .replace("100 + cursor", "123 + cursor")
                .replace("900 + cursor", "950 + cursor")
        );
        for trips in [1, 3, 8] {
            let p = check(&shifted.replace(old, &format!("0..{trips}"))).unwrap();
            let key = format!("m{}::run_epoch", p.entry);
            let plan = p.continuation(&key).unwrap();
            assert_eq!(plan.counted_loop.as_ref().unwrap().trips, trips);
            assert_eq!(plan.packed_targets(), (trips << 20) | 0x70024);
            assert!(plan
                .unit_await
                .as_ref()
                .unwrap()
                .matches(&p, &p.functions[&key], plan));
            assert!(p.is_async_driver(&format!("m{}::entry_point", p.entry)));
        }
    }
}

#[test]
fn unit_range_rejects_illegal_induction_second_wait_or_wrong_ownership() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        ("0..8", "0..0"),
        ("0..8", "0..9"),
        ("0..8", "1..8"),
        ("0..8", "0..(3+5)"),
        ("0..8", "0..held.Get()"),
        ("let i = held.Get();", "var i = held.Get();"),
        (
            "let lexical = held.Clone();",
            "let lexical = owner.Clone();",
        ),
        ("await step;", "await first;"),
        ("await last;", "await step;"),
        (
            "let lexical = held.Clone();",
            "let extra = await step; let lexical = held.Clone();",
        ),
        (
            "let outcome_done = await last;",
            "Io.Println(1); let outcome_done = await last;",
        ),
        (
            "observe(i, lexical.Get(), ready)",
            "observe(lexical.Get(), i, ready)",
        ),
        (
            "observe(i, lexical.Get(), ready)",
            "observe(i, lexical.Get(), start)",
        ),
        (
            "observe(i, lexical.Get(), ready)",
            "observe(i, held.Get(), ready)",
        ),
        ("payload < 0 && index == 2", "index == 2 && payload < 0"),
        ("if !ready {", "if ready {"),
        (
            "start && done && i == held.Get()",
            "start && (done && i == held.Get())",
        ),
        (
            "TaskOutcome.Ready() => true",
            "TaskOutcome.Ready() => false",
        ),
        (
            "let task = counted(",
            "let other = counted(a,b,c,owner); let task = counted(",
        ),
        ("drive(41);", "for i in 0..1 {drive(41);}"),
        ("fn main() {", "fn hidden(){drive(1);} fn main() {"),
    ] {
        reject_select(RANGE_COUNTED, old, new);
    }
}

#[test]
fn unit_range_rejects_ambiguous_guard_and_unearned_exit() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        ("break;", "continue;"),
        ("break;", "Io.Println(1); break;"),
        ("if should_break(", "if ready {break;} if should_break("),
        ("if should_break(", "if !should_break("),
        ("if should_break(", "Io.Println(1); if should_break("),
        (
            "should_break(ready, index, local.Get())",
            "should_break(start, index, local.Get())",
        ),
        (
            "return !ready || index == limit;",
            "return index == limit || !ready;",
        ),
        (
            "return !ready || index == limit;",
            "return !ready && index == limit;",
        ),
        ("limit == -9 && index == 1", "limit == -9 || index == 1"),
        ("Io.Println(100 + index);", "Io.Println(index + 100);"),
        ("Io.Println(900 + index);", "Io.Println(900 + held.Get());"),
        (
            "TaskOutcome.Cancelled() => false",
            "TaskOutcome.Cancelled() => true",
        ),
        (
            "let outcome_ready = await step;",
            "let outcome_ready = await last;",
        ),
        (
            "let outcome_ready = await step;",
            "let wrong = first; let outcome_ready = await step;",
        ),
        ("fn main() {", "fn hidden(){Task.Launch(main);} fn main() {"),
    ] {
        reject_select(RANGE_GUARDED, old, new);
    }
}
