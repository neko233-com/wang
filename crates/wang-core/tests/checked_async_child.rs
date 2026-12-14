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

#[path = "support/checked_async_serial.rs"]
mod serial;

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

const PIPELINE: &str = include_str!("support/typed_async_pipeline.wang.txt");

#[test]
fn structured_child_derives_pc0_and_pc1_from_the_only_launch() {
    use wang_core::ir::Statement;
    if !TYPED_ASYNC_ENABLED {
        assert!(check(PIPELINE).is_err());
        return;
    }
    for source in [
        PIPELINE.to_string(),
        PIPELINE.replace("seed * 2", "seed / seed"),
        PIPELINE.replace("ratio(divisor);", "ratio(-2147483648);"),
        PIPELINE.replace("ratio(divisor);", "ratio(2147483647);"),
    ] {
        let p = check(&source).unwrap();
        let key = format!("m{}::measure", p.entry);
        let worker = &p.functions[&key];
        let plan = p.continuation(&key).unwrap();
        let b = executable_body(&p, worker).unwrap().unwrap();
        let child = plan.child_start.as_ref().unwrap();
        assert!(child.matches(&p, worker, plan));
        assert_eq!(child.ordinal(), 2);
        let prefix = child.prefix(b).unwrap();
        assert_eq!(prefix.len(), 2);
        for (ins, name) in prefix.iter().zip(["twice", "divisor"]) {
            assert!(matches!(&ins.op, Statement::Bind { name: n, .. } if n == name));
        }
        let arg = child.argument(b).unwrap();
        assert_eq!(plan.packed_targets(), RESUME_PRODUCED_I32);
        assert!(plan.spills.is_empty());
        assert_eq!(plan.slots, [ResumeSlot::Scalar, ResumeSlot::Channel]);
        let [site] = plan.sites.as_slice() else {
            panic!()
        };
        assert_eq!(site.pc, ResumePc::FIRST);
        assert_eq!(site.edge, ResumeEdge::Stop);
        assert_eq!(
            (
                site.incoming_mask,
                site.new_spill_mask,
                site.writeback_mask,
                site.outgoing_mask
            ),
            (0, 0, 0, 0)
        );
        let [wait, project, adjust, branch] = site.instructions(b).unwrap() else {
            panic!("the launch is neither replayed nor counted in the resume step");
        };
        let Statement::Bind { init: delivery, .. } = &wait.op else {
            panic!()
        };
        let ExprKind::Await(operand) = &delivery.kind else {
            panic!()
        };
        assert_eq!(delivery.id, child.await_id);
        assert_eq!(operand.id, child.await_operand());
        assert_ne!(arg.id, operand.id);
        let Statement::Bind { init: matched, .. } = &project.op else {
            panic!()
        };
        let ExprKind::Match { subject, .. } = &matched.kind else {
            panic!()
        };
        assert_eq!(matched.id, child.match_id());
        assert_eq!(subject.id, child.subject_id());
        assert!(matches!(adjust.op, Statement::Bind { .. }));
        assert!(matches!(branch.op, Statement::Branch { .. }));
    }
}

const SILENT: &str = r#"
fn blend(item: int32) -> int32 { return item * 3 + 1; }
async fn invert(den: int32) -> int32 { return den * den - 5; }
async fn reduce(raw: int32) {
    let active: bool = raw > 0;
    let folded: int32 = raw % 9;
    let moved: int32 = folded + 4;
    let ticket = invert(moved);
    let reply = await ticket;
    let scaled: int32 = match (reply) {
        TaskOutcome.Failed() => raw,
        TaskOutcome.Ready(v) => blend(v),
        TaskOutcome.Cancelled() => 0
    };
    let local: int32 = blend(scaled);
    if local > raw { let smaller: int32 = local - raw; }
}
fn main() { let work = reduce(13); work.Join(); }
"#;

#[test]
fn structured_child_does_not_require_output_or_a_fixed_statement_count() {
    let empty = SOURCE.replace("Io.Println(result);", "");
    for (source, name, prefix, step) in
        [(empty.as_str(), "consume", 0, 2), (SILENT, "reduce", 3, 4)]
    {
        if !TYPED_ASYNC_ENABLED {
            assert!(check(source).is_err());
            continue;
        }
        let p = check(source).unwrap();
        let key = format!("m{}::{name}", p.entry);
        let worker = &p.functions[&key];
        let plan = p.continuation(&key).unwrap();
        let b = executable_body(&p, worker).unwrap().unwrap();
        let child = plan.child_start.as_ref().unwrap();
        assert_eq!(child.prefix(b).unwrap().len(), prefix);
        assert_eq!(plan.sites[0].instructions(b).unwrap().len(), step);
        assert_eq!(plan.slots, [ResumeSlot::Scalar]);
        assert!(child.matches(&p, worker, plan));
        if name == "reduce" {
            assert!(p.may_unwind_fallible_task(&format!("m{}::blend", p.entry)));
        }
    }
}

#[test]
fn structured_child_live_first_definition_in_each_region_and_helper_inputs() {
    for (old, new) in [
        ("=> value,", "=> twice,"),
        ("reading + 1", "reading + twice"),
        ("out.TrySend(reading);", "out.TrySend(twice);"),
        ("adjusted > 0", "adjusted > twice"),
    ] {
        let source = PIPELINE.replace(old, new);
        assert_ne!(source, PIPELINE);
        if !TYPED_ASYNC_ENABLED {
            assert!(check(&source).is_err());
            continue;
        }
        let p = check(&source).unwrap();
        assert_live(&p, "measure", &[0]);
    }
    let moved = SILENT.replace("=> raw,", "=> moved,");
    if TYPED_ASYNC_ENABLED {
        assert_live(&check(&moved).unwrap(), "reduce", &[2]);
    } else {
        assert!(check(&moved).is_err());
    }
}

#[test]
fn structured_child_has_no_unchecked_preparation_arm_or_effect() {
    for (source, old, new) in [
        (PIPELINE, "let twice:", "var twice:"),
        (PIPELINE, "let twice:", "Time.SleepMs(1); let twice:"),
        (PIPELINE, "ratio(divisor);", "ratio(divisor + 1);"),
        (
            PIPELINE,
            "let delivered =",
            "let copy = request; let delivered =",
        ),
        (
            PIPELINE,
            "let adjusted:",
            "let copy = await request; let adjusted:",
        ),
        (
            PIPELINE,
            "let adjusted:",
            "let other = ratio(seed); let adjusted:",
        ),
        (PIPELINE, "out.TrySend(reading);", "out.Send(reading);"),
        (PIPELINE, "out.TrySend(adjusted);", "Time.SleepMs(1);"),
        (
            SILENT,
            "return item * 3",
            "Time.SleepMs(1); return item * 3",
        ),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(changed, source);
        let errors = check(&changed).unwrap_err();
        if TYPED_ASYNC_ENABLED {
            assert!(
                errors
                    .iter()
                    .any(|d| d.code.as_deref() == Some("E_ASYNC_UNPROVEN") && d.span.is_some()),
                "{new}: {errors:?}"
            );
        }
    }
}

#[test]
fn structured_child_rebuilds_cached_and_source_proofs_including_leaf_and_scalar_ids() {
    use wang_core::ast::Stmt;
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p = check(PIPELINE).unwrap();
    let key = format!("m{}::measure", p.entry);
    let plan = p.continuation(&key).unwrap();
    let child = plan.child_start.as_ref().unwrap();
    let worker = &p.functions[&key];
    assert!(child.matches(&p, worker, plan));

    let mut forged = plan.clone();
    forged.sites[0].new_spill_mask = 1;
    assert!(!child.matches(&p, worker, &forged));

    let mut stale = (*p).clone();
    let block = stale
        .functions
        .get_mut(&key)
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let Stmt::Let { init, .. } = &mut block.stmts[0] else {
        panic!()
    };
    let ExprKind::Binary { right, .. } = &mut init.kind else {
        panic!()
    };
    // The old IDs and still-legal types are not enough to trust a warm cache.
    right.kind = ExprKind::Int(3);
    assert!(!child.matches(&stale, &stale.functions[&key], plan));

    let mut stale = (*p).clone();
    let leaf = stale
        .functions
        .get_mut(&child.target)
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let Stmt::Return {
        value: Some(ret), ..
    } = &mut leaf.stmts[0]
    else {
        panic!()
    };
    let ExprKind::Binary { left, .. } = &mut ret.kind else {
        panic!()
    };
    left.kind = ExprKind::Int(9);
    assert!(!child.matches(&stale, &stale.functions[&key], plan));

    let mut stale = (*p).clone();
    stale.resolutions[child.await_id as usize] = Res::None;
    assert!(!child.matches(&stale, &stale.functions[&key], plan));
}

const MIXED: &str = include_str!("support/typed_async_live.wang.txt");
const SPARSE: &str = include_str!("support/typed_async_sparse.wang.txt");
const MIXED_LIVE: &[usize] = &[1, 2, 3, 4, 6, 7, 8, 9, 10, 11];

fn assert_live(p: &CheckedProject, name: &str, ordinals: &[usize]) {
    use wang_core::ir::{ResumeRegion, Statement, MAX_CHILD_SPILLS, RESUME_SPILLS};
    use wang_core::types::IntTy;
    assert_eq!(MAX_CHILD_SPILLS, RESUME_SPILLS - 2);
    assert!(ordinals.len() <= MAX_CHILD_SPILLS);
    let key = format!("m{}::{name}", p.entry);
    let worker = &p.functions[&key];
    let plan = p.continuation(&key).unwrap();
    let child = plan.child_start.as_ref().unwrap();
    let body = executable_body(p, worker).unwrap().unwrap();
    let prefix = child.prefix(body).unwrap();
    assert!(child.matches(p, worker, plan));
    assert_eq!(plan.packed_targets(), RESUME_PRODUCED_I32);
    assert_eq!(plan.packed_edges(), 0);
    assert_eq!(child.live().len(), ordinals.len());
    assert_eq!(plan.spills.len(), ordinals.len());
    let [site] = plan.sites.as_slice() else {
        panic!()
    };
    assert_eq!(site.pc, ResumePc::FIRST);
    assert_eq!(site.edge, ResumeEdge::Stop);
    assert_eq!(site.await_id, child.await_id);
    let mask = (1i64 << ordinals.len()) - 1;
    assert_eq!(child.live_mask(), mask);
    assert_eq!((site.incoming_mask, site.outgoing_mask), (mask, mask));
    assert_eq!((site.new_spill_mask, site.writeback_mask), (0, 0));
    for (slot, &index) in ordinals.iter().enumerate() {
        let Statement::Bind { name, init } = &prefix[index].op else {
            panic!()
        };
        let selected = &child.live()[slot];
        let spill = &plan.spills[slot];
        assert_eq!((selected.ordinal, selected.init), (index, init.id));
        assert_eq!(&selected.binding, name);
        assert_eq!(selected.binding, spill.binding);
        assert_eq!(selected.ty, spill.ty);
        match &p.types[init.id as usize] {
            Type::LitInt(v) if i32::try_from(*v).is_ok() => {
                assert_eq!(spill.ty, Type::Int(IntTy::I32))
            }
            ty => assert_eq!(&spill.ty, ty),
        }
        assert!(matches!(spill.ty, Type::Bool | Type::Int(IntTy::I32)));
        assert!(!spill.mutable);
        assert_eq!(spill.region, ResumeRegion::ROOT);
    }
}

#[test]
fn structured_child_live_dense_union_ignores_initializer_dependencies_and_first_use_order() {
    if !TYPED_ASYNC_ENABLED {
        assert!(check(MIXED).is_err() && check(SPARSE).is_err());
        return;
    }
    let full = check(MIXED).unwrap();
    assert_live(&full, "measure", MIXED_LIVE);
    let plan = full
        .continuation(&format!("m{}::measure", full.entry))
        .unwrap();
    assert_eq!(plan.child_start.as_ref().unwrap().ordinal(), 12);
    assert_eq!(
        plan.spills
            .iter()
            .enumerate()
            .filter_map(|(i, s)| (s.ty == Type::Bool).then_some(i))
            .collect::<Vec<_>>(),
        [1, 9]
    );
    assert_live(&check(SPARSE).unwrap(), "measure", &[11]);
    assert_live(&check(PIPELINE).unwrap(), "measure", &[]);
    let inferred = PIPELINE
        .replace("let twice: int32 = seed * 2;", "let twice = 3;")
        .replace("reading + 1", "reading + twice");
    assert_live(&check(&inferred).unwrap(), "measure", &[0]);
    // Thirteen prefix bindings still occupy only the selected words.
    // Read in reverse and repeat, including the first and last usable bit.
    for count in 0..=wang_core::ir::MAX_CHILD_SPILLS {
        let mut expr = String::from("reading");
        for i in (0..count).rev() {
            expr.push_str(&format!(" + step{i} + step{i}"));
        }
        let changed = SPARSE.replace("reading + step11", &expr);
        let p = check(&changed).unwrap();
        assert_live(&p, "measure", &(0..count).collect::<Vec<_>>());
    }
}

#[test]
fn structured_child_live_overflow_points_to_the_distinct_eleventh_read() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    // This final else executes after ten distinct reads on the lexical
    // union. A preceding repeated use of floor must not exhaust the limit.
    let source = MIXED
        .replace("\r\n", "\n")
        .replace("out.TrySend(floor);", "out.TrySend(floor + floor + base);");
    let pos = source.rfind("base").unwrap();
    let errors = check(&source).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|d| d.code.as_deref() == Some("E_ASYNC_UNPROVEN")
                && d.span
                    .is_some_and(|s| s.start as usize == pos && s.end as usize == pos + 4)),
        "{errors:?}"
    );
}

#[test]
fn structured_child_live_resolves_lexical_definitions_not_strings_or_payload_names() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let local = PIPELINE.replace(
        "out.TrySend(adjusted);",
        "let twice: int32 = adjusted; out.TrySend(twice);",
    );
    assert_live(&check(&local).unwrap(), "measure", &[]);
    let outer = local.replace("out.TrySend(reading);", "out.TrySend(twice);");
    assert_live(&check(&outer).unwrap(), "measure", &[0]);
    let init = local.replace(
        "twice: int32 = adjusted;",
        "twice: int32 = twice + adjusted;",
    );
    assert_live(&check(&init).unwrap(), "measure", &[0]);
    let helper = SILENT.replace("item", "moved");
    assert_live(&check(&helper).unwrap(), "reduce", &[]);
    let shadow = PIPELINE.replace("Ready(value) => value", "Ready(twice) => twice");
    let diagnostics = check(&shadow).unwrap_err();
    assert!(diagnostics
        .iter()
        .any(|d| d.code.as_deref() == Some("E_PAYLOAD_ENUM_PATTERN") && d.span.is_some()));
    for bad in [
        MIXED.replace("let bias:", "var bias:"),
        MIXED.replace("let even:", "var even:"),
        MIXED.replace("let score:", "let extra = await request; let score:"),
        MIXED.replace("let request =", "let owner = Arc.New(seed); let request ="),
    ] {
        let errors = check(&bad).unwrap_err();
        assert!(errors.iter().any(|d| d.span.is_some()), "{errors:?}");
    }
}

#[test]
fn structured_child_live_rejects_mutated_masks_binding_types_and_use_edges() {
    use wang_core::ast::Stmt;
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p = check(MIXED).unwrap();
    let key = format!("m{}::measure", p.entry);
    let worker = &p.functions[&key];
    let plan = p.continuation(&key).unwrap();
    let child = plan.child_start.as_ref().unwrap();
    for mode in 0..6 {
        let mut bad = plan.clone();
        match mode {
            0 => bad.spills.swap(2, 3),
            1 => bad.spills[0].ty = Type::Bool,
            2 => bad.spills[0].mutable = true,
            3 => bad.sites[0].writeback_mask = 1,
            4 => bad.sites[0].incoming_mask |= 1 << 10,
            _ => bad.sites[0].outgoing_mask = 0,
        }
        assert!(!child.matches(&p, worker, &bad));
    }
    // A fresh source with the same IDs, live set, order and mask, but
    // different uses of two equally typed defs must invalidate warm IR.
    let mut stale = (*p).clone();
    let src = stale
        .functions
        .get_mut(&key)
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let Stmt::If { then_block, .. } = src.stmts.last_mut().unwrap() else {
        panic!()
    };
    let Stmt::Expr(call) = &mut then_block.stmts[0] else {
        panic!()
    };
    let ExprKind::Call { args, .. } = &mut call.kind else {
        panic!()
    };
    let ExprKind::Binary { left, right, .. } = &mut args[0].kind else {
        panic!()
    };
    let ExprKind::Binary { right: other, .. } = &mut left.kind else {
        panic!()
    };
    std::mem::swap(&mut other.kind, &mut right.kind);
    assert!(!child.matches(&stale, &stale.functions[&key], plan));
}

#[test]
fn structured_child_live_cold_rebuilds_each_layout_from_its_own_checked_source() {
    use std::path::PathBuf;
    use wang_core::driver::Build;
    use wang_core::wanglib::{encode_for, open_bytes};

    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let encode = |s: &str| {
        let b = Build::from_checked(check(s).unwrap(), PathBuf::from("."), "live_probe", "1.0.0");
        encode_for(&b, "server").unwrap()
    };
    // Neither original project is retained. Same entry, package name and
    // version do not authorize sharing a frame across these ordinary loads.
    let first = open_bytes(&encode(MIXED)).unwrap();
    let other = open_bytes(&encode(SPARSE)).unwrap();
    assert_live(&first.program, "measure", MIXED_LIVE);
    assert_live(&other.program, "measure", &[11]);
    let a = &first.program;
    let b = &other.program;
    let ak = format!("m{}::measure", a.entry);
    let bk = format!("m{}::measure", b.entry);
    let ap = a.continuation(&ak).unwrap();
    let bp = b.continuation(&bk).unwrap();
    let ac = ap.child_start.as_ref().unwrap();
    let bc = bp.child_start.as_ref().unwrap();
    assert!(!ac.matches(b, &b.functions[&bk], bp));
    assert!(!bc.matches(a, &a.functions[&ak], ap));
    assert!(!ac.matches(b, &b.functions[&bk], ap));
}
