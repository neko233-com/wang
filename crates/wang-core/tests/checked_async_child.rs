//! Static checks only. These tests do not launch a VM, PE, channel or task.
use std::sync::Arc;
use wang_core::{
    ast::{ExprId, ExprKind},
    checker::Res,
    driver::build_sources,
    ir::{
        executable_body, AsyncOutput, Inputs, ResumeEdge, ResumePc, ResumeSlot, TaskOutcomeCase,
        RESUME_PRODUCED_I32, TYPED_ASYNC_ENABLED,
    },
    CheckedProject, Diagnostic, Type,
};

const SOURCE: &str = r#"
async fn score(n:int32) -> int32 { return n; }
async fn consume(n:int32) {
    let child = score(n);
    let outcome = await child;
    let result:int32 = match (outcome) {
        TaskOutcome.Ready(value) => value,
        TaskOutcome.Cancelled() => -1,
        TaskOutcome.Failed() => -2
    };
    Io.Println(result);
}
fn main() {
    let job = consume(7);
    job.Join();
}
"#;

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn starts_and_nominal_outcome_bind_original_ids_or_legacy_rejects_the_source() {
    if !TYPED_ASYNC_ENABLED {
        assert!(
            check(SOURCE).is_err(),
            "legacy compiler must not accept the typed source"
        );
        return;
    }
    let p = check(SOURCE).unwrap();
    let consumer = format!("m{}::consume", p.entry);
    let producer = format!("m{}::score", p.entry);
    assert!(p.is_async_producer(&producer));
    assert!(!p.is_async_producer(&consumer));
    assert!(p.may_unwind_fallible_task(&consumer) && p.may_unwind_fallible_task(&producer));
    let starts = (0..p.resolutions.len() as ExprId)
        .filter_map(|id| p.async_start(id).map(|start| (id, start)))
        .collect::<Vec<_>>();
    assert_eq!(starts.len(), 2);
    assert!(starts
        .iter()
        .any(|(_, s)| s.target == consumer && s.result == AsyncOutput::Unit));
    let plan = p.continuation(&consumer).unwrap();
    let child = plan.child_start.as_ref().unwrap();
    assert!(starts.iter().any(|(id, s)| *id == child.producer
        && s.target == producer
        && s.result == AsyncOutput::Int32));
    assert_eq!(child.target, producer);
    assert_eq!(plan.packed_targets(), RESUME_PRODUCED_I32);
    assert_eq!(plan.packed_edges(), 0);
    assert_eq!(plan.slots, [ResumeSlot::Scalar]);
    assert!(plan.spills.is_empty() && plan.deadline_start.is_none() && plan.counted_loop.is_none());
    assert_eq!(plan.sites.len(), 1);
    let site = plan.site(ResumePc::FIRST).unwrap();
    assert_eq!(site.await_id, child.await_id);
    assert_eq!(site.edge, ResumeEdge::Stop);
    let body = executable_body(&p, &p.functions[&consumer])
        .unwrap()
        .unwrap();
    let argument = child.argument(body).unwrap();
    assert!(matches!(&argument.kind,ExprKind::Ident(n) if n=="n"));
    let alternate = executable_body(&p, &p.functions[&producer])
        .unwrap()
        .unwrap();
    assert!(child.argument(alternate).is_none());
    let wang_core::ir::Statement::Bind { init, .. } = &site.instructions(body).unwrap()[0].op
    else {
        panic!()
    };
    assert_eq!(init.id, child.await_id);
    let Res::Compute { op } = p.resolutions[init.id as usize] else {
        panic!()
    };
    assert_eq!(op.opcode(), "await.child.int32");
    assert!(
        matches!(op.bind(init).unwrap(),Inputs::AwaitChildI32(e) if matches!(&e.kind,ExprKind::Ident(n) if n=="child"))
    );
    for terminal in [
        TaskOutcomeCase::Ready,
        TaskOutcomeCase::Cancelled,
        TaskOutcomeCase::Failed,
    ] {
        let expected = terminal.descriptor(p.entry);
        assert_eq!(
            p.types[init.id as usize],
            Type::PayloadEnum(expected.enum_key().into())
        );
        assert_eq!(
            p.resolutions
                .iter()
                .filter(|r| matches!(r,Res::PayloadPattern {case,..} if case==&expected))
                .count(),
            1
        );
    }
}

#[test]
fn child_ranges_and_checked_error_arithmetic_are_not_status_encodings() {
    for value in ["-2147483648", "2147483647", "n / n"] {
        let source = SOURCE.replace("return n;", &format!("return {value};"));
        let result = check(&source);
        if TYPED_ASYNC_ENABLED {
            result.unwrap();
        } else {
            assert!(result.is_err());
        }
    }
    let source = SOURCE
        .replace("consume(n:int32)", "consume(n:int32, out:Channel<int32>)")
        .replace("Io.Println(result);", "out.TrySend(result);")
        .replace(
            "let job = consume(7);",
            "let out:Channel<int32> = Channel.Create(2); let job = consume(7,out);",
        );
    let p = check(&source);
    if TYPED_ASYNC_ENABLED {
        let p = p.unwrap();
        assert_eq!(
            p.continuation(&format!("m{}::consume", p.entry))
                .unwrap()
                .slots,
            [ResumeSlot::Scalar, ResumeSlot::Channel]
        );
    } else {
        assert!(p.is_err());
    }
}

#[test]
fn no_escape_replay_forged_case_or_partial_coverage() {
    for (old, new, expected) in [
        ("let child =", "var child =", Some("E_ASYNC_UNPROVEN")),
        ("let child =", "let child:Task =", Some("E_ASYNC_UNPROVEN")),
        (
            "let outcome =",
            "let alias = child; let outcome =",
            Some("E_ASYNC_UNPROVEN"),
        ),
        (
            "let result:",
            "let again = await child; let result:",
            Some("E_ASYNC_UNPROVEN"),
        ),
        ("await child;", "await child.Join();", None),
        ("await child;", "await 7;", None),
        (
            "TaskOutcome.Ready(value)",
            "TaskOutcome.Ready()",
            Some("E_PAYLOAD_ENUM_PATTERN"),
        ),
        (
            "TaskOutcome.Failed() => -2",
            "TaskOutcome.Pending() => -2",
            Some("E_PAYLOAD_ENUM_PATTERN"),
        ),
        (
            "TaskOutcome.Failed() => -2",
            "_ => -2",
            Some("E_ASYNC_UNPROVEN"),
        ),
        (
            ",\n        TaskOutcome.Failed() => -2",
            "",
            Some("E_MATCH_MISSING"),
        ),
        ("return n;", "return 2147483648;", None),
        (
            "return n;",
            "Io.Println(n); return n;",
            Some("E_ASYNC_UNPROVEN"),
        ),
        ("return n;", "return score(n);", Some("E_ASYNC_UNPROVEN")),
        ("score(n);", "score(n + 1);", Some("E_ASYNC_UNPROVEN")),
        (
            "async fn score",
            "pub async fn score",
            Some("E_ASYNC_UNPROVEN"),
        ),
        (
            "let job =",
            "let consume = 1; let job =",
            Some("E_ASYNC_UNPROVEN"),
        ),
        (
            "let job =",
            "let raw = score(7); let job =",
            Some("E_ASYNC_UNPROVEN"),
        ),
        (
            "let job =",
            "let alias = consume; let job =",
            Some("E_ASYNC_UNPROVEN"),
        ),
        (
            "let job =",
            "let stray = Task.Launch(consume,7); let job =",
            Some("E_ASYNC_UNPROVEN"),
        ),
        ("let job =", "let job:Task =", Some("E_ASYNC_UNPROVEN")),
        (
            "async fn score",
            "enum TaskOutcome { Ready(int32), Cancelled(), Failed() } async fn score",
            Some("E_PAYLOAD_ENUM_PATTERN"),
        ),
    ] {
        let changed = SOURCE.replace(old, new);
        assert_ne!(changed, SOURCE);
        let errors = check(&changed).unwrap_err();
        if let (true, Some(code)) = (TYPED_ASYNC_ENABLED, expected) {
            assert!(
                errors
                    .iter()
                    .any(|e| e.code.as_deref() == Some(code) && e.span.is_some()),
                "{new}: {errors:?}"
            );
        }
    }
}

#[test]
fn no_inline_execution_mode_for_unsupported_calls_and_retained_unit_proof_is_unchanged() {
    let old = "async fn score(n:int32)->int32 {return n;} fn main() { let raw:int32 = score(7); }";
    assert_eq!(check(old).is_err(), TYPED_ASYNC_ENABLED);
    let unit = "fn done(){} async fn watch(t:Task) { let ok = await t.Join(); }
        fn main() { let t = Task.Launch(done); let w = Task.LaunchResumable(watch,t); w.Join(); }";
    let p = check(unit).unwrap();
    let plan = p.continuation(&format!("m{}::watch", p.entry)).unwrap();
    assert_eq!(plan.sites.len(), 1);
    assert!(plan.child_start.is_none());
    assert_eq!(plan.slots, [ResumeSlot::Task]);
}
