//! Checked source only. VM/PE probes own actual admission and delivery.
use super::{
    build_sources, check, executable_body, CheckedProject, ExprKind, ResumeEdge, ResumePc, Type,
    RESUME_PRODUCED_I32, TYPED_ASYNC_ENABLED,
};
use wang_core::{
    ast::Stmt,
    ir::{ChildPolicy, ContinuationPlan, Statement},
    types::IntTy,
};

#[path = "typed_async_serial_cases.rs"]
mod cases;
#[path = "checked_async_serial_argument.rs"]
mod argument;

const SERIAL: &str = include_str!("typed_async_serial.wang.txt");

fn verified<'a>(p: &'a CheckedProject, name: &str) -> &'a ContinuationPlan {
    let key = format!("m{}::{name}", p.entry);
    let worker = &p.functions[&key];
    let plan = p.continuation(&key).unwrap();
    let body = executable_body(p, worker).unwrap().unwrap();
    let [first, last] = &plan.sites[..] else {
        panic!("two serial sites required")
    };
    assert_eq!((first.pc.number(), last.pc.number()), (1, 2));
    assert_eq!(plan.packed_targets(), RESUME_PRODUCED_I32);
    assert_eq!(plan.packed_edges(), 2);
    assert_eq!(first.edge, ResumeEdge::Jump(last.pc));
    assert_eq!(last.edge, ResumeEdge::Stop);
    let edge = plan.child_edge(first.pc, last.pc).unwrap();
    assert_eq!(edge.policy, ChildPolicy::AfterExhaustiveMatch);
    assert!(plan.child_edge(last.pc, first.pc).is_none());
    assert!(plan.child_edge(first.pc, first.pc).is_none());
    assert_eq!(edge.carry_mask & (edge.kill_mask | edge.birth_mask), 0);
    assert_eq!(first.incoming_mask, edge.carry_mask | edge.kill_mask);
    assert_eq!(first.new_spill_mask, edge.birth_mask);
    assert_eq!(first.outgoing_mask, edge.carry_mask | edge.birth_mask);
    assert_eq!(first.outgoing_mask, last.incoming_mask);
    assert_eq!(last.outgoing_mask, last.incoming_mask);
    assert_eq!(
        last.new_spill_mask | last.writeback_mask | first.writeback_mask,
        0
    );
    let a = plan.child_site(first.pc).unwrap();
    let b = plan.child_site(last.pc).unwrap();
    assert_eq!(plan.child_start.as_ref(), Some(a));
    assert_eq!(a.prefix(body).unwrap().len(), a.ordinal());
    assert!(b.prefix(body).is_none());
    assert_eq!(
        first.instructions(body).unwrap().len(),
        b.ordinal() - a.ordinal() - 1
    );
    assert_eq!(
        last.instructions(body).unwrap().len(),
        body.instructions.len() - b.ordinal() - 1
    );
    let mut ids = std::collections::BTreeSet::new();
    for (site, child) in [(first, a), (last, b)] {
        let start = p.async_start(child.producer).unwrap();
        assert_eq!(start.target, child.target);
        assert!(p.may_unwind_fallible_task(&child.target));
        assert!(child.matches(p, worker, plan));
        assert_eq!(site.await_id, child.await_id);
        assert_eq!(site.incoming_mask, child.live_mask());
        assert!(child.live_at(10).is_none() && child.live_at(usize::MAX).is_none());
        let live: Vec<_> = (0..10).filter_map(|i| child.live_at(i)).collect();
        assert!(live.into_iter().eq(child.live()));
        let instr = site.instructions(body).unwrap();
        let Statement::Bind { init: wait, .. } = &instr[0].op else {
            panic!()
        };
        let Statement::Bind { init: matched, .. } = &instr[1].op else {
            panic!()
        };
        assert_eq!(wait.id, child.await_id);
        assert_eq!(matched.id, child.match_id());
        for id in [
            child.producer,
            child.argument(body).unwrap().id,
            child.await_id,
            child.await_operand(),
            child.match_id(),
            child.subject_id(),
        ] {
            assert!(ids.insert(id), "reused executable ID {id}");
        }
    }
    plan
}

#[test]
fn same_bits_describe_new_definitions_only_after_the_delivery_edge() {
    if !TYPED_ASYNC_ENABLED {
        assert!(check(SERIAL).is_err());
        return;
    }
    for source in [
        SERIAL.to_owned(),
        SERIAL.replace("x - 7;", "(x - 7) / (seed - 4);"),
    ] {
        let p = check(&source).unwrap();
        let plan = verified(&p, "measure");
        let second = plan.sites[1].pc;
        let first = plan.child_site(ResumePc::FIRST).unwrap();
        let after = plan.child_site(second).unwrap();
        let edge = plan.child_edge(ResumePc::FIRST, second).unwrap();
        assert_eq!((first.ordinal(), after.ordinal()), (3, 9));
        assert_eq!(
            (edge.carry_mask, edge.kill_mask, edge.birth_mask),
            (1, 6, 6)
        );
        assert_eq!((first.live_mask(), after.live_mask()), (7, 7));
        assert_eq!(first.live_at(0), after.live_at(0));
        assert_eq!(
            first.live().iter().map(|v| v.ordinal).collect::<Vec<_>>(),
            [0, 1, 2]
        );
        assert_eq!(
            after.live().iter().map(|v| v.ordinal).collect::<Vec<_>>(),
            [0, 5, 6]
        );
        assert_eq!(after.live_at(1).unwrap().init, first.match_id());
        assert_eq!(first.live_at(1).unwrap().ty, Type::Bool);
        assert_eq!(first.live_at(2).unwrap().ty, Type::Int(IntTy::I32));
        assert_eq!(after.live_at(1).unwrap().ty, Type::Int(IntTy::I32));
        assert_eq!(after.live_at(2).unwrap().ty, Type::Bool);
        let body = executable_body(&p, &p.functions[&format!("m{}::measure", p.entry)])
            .unwrap()
            .unwrap();
        assert!(matches!(&after.argument(body).unwrap().kind, ExprKind::Ident(n) if n=="d"));
        assert!(after.live().iter().all(|v| v.binding != "d"));
    }
}

#[test]
fn through_carry_preserves_a_high_slot_and_does_not_force_dense_restore() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (source, a, b, carry) in [
        (cases::full(), 1023, 1023, 1017),
        (cases::sparse(), 15, 8, 8),
    ] {
        let p = check(&source).unwrap();
        let plan = verified(&p, "measure");
        let (one, two) = (plan.sites[0].pc, plan.sites[1].pc);
        let edge = plan.child_edge(one, two).unwrap();
        assert_eq!(edge.carry_mask, carry);
        let first = plan.child_site(one).unwrap();
        let last = plan.child_site(two).unwrap();
        assert_eq!((first.live_mask(), last.live_mask()), (a, b));
        for slot in 0..10 {
            let bit = 1 << slot;
            assert_eq!(first.live_at(slot).is_some(), a & bit != 0);
            assert_eq!(last.live_at(slot).is_some(), b & bit != 0);
            if carry & bit != 0 {
                assert_eq!(first.live_at(slot), last.live_at(slot));
            }
        }
    }
}

#[test]
fn same_leaf_twice_with_zero_slots_no_observer_and_two_independent_subjects() {
    let source = r#"
async fn shift(n: int32) -> int32 { return n - 12; }
async fn fold(input: int32) {
    let base = shift(input);
    let past = await base;
    let next: int32 = match (past) {
        TaskOutcome.Cancelled() => 0,
        TaskOutcome.Ready(v) => v,
        TaskOutcome.Failed() => 1
    };
    let current = shift(next);
    let recent = await current;
    let last: int32 = match (recent) {
        TaskOutcome.Failed() => 2,
        TaskOutcome.Ready(w) => w,
        TaskOutcome.Cancelled() => 3
    };
}
fn main() { let job = fold(29); job.Join(); }
"#;
    if !TYPED_ASYNC_ENABLED {
        assert!(check(source).is_err());
        return;
    }
    let p = check(source).unwrap();
    let plan = verified(&p, "fold");
    assert!(plan.sites.iter().all(|site| site.incoming_mask == 0));
    assert!(plan
        .sites
        .iter()
        .all(|site| plan.child_site(site.pc).unwrap().target == format!("m{}::shift", p.entry)));
    // The only retained definition here is introduced by the first match.
    let other = source.replace("=> w,", "=> w + next,");
    let p = check(&other).unwrap();
    let plan = verified(&p, "fold");
    assert_eq!(plan.sites[0].incoming_mask, 0);
    assert_eq!(plan.sites[1].incoming_mask, 1);
    assert_eq!(
        plan.child_site(plan.sites[1].pc)
            .unwrap()
            .live_at(0)
            .unwrap()
            .ordinal,
        2
    );
}

#[test]
fn second_cut_rejects_its_eleventh_distinct_read_at_the_exact_use() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let source = cases::full()
        .replace("\r\n", "\n")
        .replace("y + keep + offset);", "y + keep + offset + d);");
    let pos = source.find("+ d);").unwrap() + 2;
    let errors = check(&source).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|d| d.code.as_deref() == Some("E_ASYNC_UNPROVEN")
                && d.message.contains("second await")
                && d.span
                    .is_some_and(|s| s.start as usize == pos && s.end as usize == pos + 1)),
        "{errors:?}"
    );
}

#[test]
fn repeated_observation_wrong_binding_conditional_start_and_unchecked_helpers_are_not_serial() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let mut bad = Vec::new();
    for (old, new) in [
        ("await second;", "await first;"),
        ("match (two)", "match (one)"),
        ("let two =", "let alias = second; let two ="),
        ("let y:", "let again = await second; let y:"),
        ("let good:", "var good:"),
        ("let d:", "return; let d:"),
        ("scale(d);", "scale(d + 1);"),
        ("out.TrySend(x);", "out.Send(x);"),
        ("if good {", "let third = scale(y); if good {"),
        ("let d:", "let owner = Arc.New(x); let d:"),
        (
            "let job =",
            "let stray = Task.Launch(measure, 4, out); let job =",
        ),
    ] {
        let changed = SERIAL.replace(old, new);
        assert_ne!(changed, SERIAL);
        bad.push(changed);
    }
    let (worker, main) = SERIAL.split_once("fn main()").unwrap();
    let (before, second) = worker.split_once("let second").unwrap();
    bad.push(format!(
        "{before}if old {{ let second {second} }} fn main(){main}"
    ));
    let helper = "fn indirect(v:int32) -> int32 { Time.SleepMs(1); return v; }";
    bad.push(format!(
        "{helper}\n{}",
        SERIAL.replace("=> -200", "=> indirect(x)")
    ));
    for changed in bad {
        let errors = check(&changed).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN") && e.span.is_some()),
            "{changed}: {errors:?}"
        );
    }
    let imported = format!(
        "import \"worker.wang\" as remote;\n{}",
        SERIAL.replace("scale(d);", "remote.scale(d);")
    );
    let errors = build_sources(
        "main.wang",
        &[
            ("main.wang".into(), imported),
            (
                "worker.wang".into(),
                "pub async fn scale(n:int32) -> int32 { return n; }".into(),
            ),
        ],
    )
    .unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN") && e.span.is_some()),
        "{errors:?}"
    );
}

#[test]
fn first_descriptor_rechecks_the_second_call_site_callee_and_edge() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p = check(SERIAL).unwrap();
    let plan = verified(&p, "measure");
    let key = format!("m{}::measure", p.entry);
    let worker = &p.functions[&key];
    let first = plan.child_start.as_ref().unwrap();
    let second = plan.child_site(plan.sites[1].pc).unwrap();
    for mode in 0..5 {
        let mut stale = plan.clone();
        match mode {
            0 => stale.sites[0].edge = ResumeEdge::Stop,
            1 => stale.sites[1].await_id = first.await_id,
            2 => stale.sites[0].new_spill_mask = 0,
            3 => stale.sites[1].incoming_mask = 1,
            _ => stale.sites[0].writeback_mask = 6,
        }
        assert!(!first.matches(&p, worker, &stale));
        assert!(!second.matches(&p, worker, &stale));
    }
    let mut changed = (*p).clone();
    changed.resolutions[second.await_id as usize] = super::Res::None;
    assert!(!first.matches(&changed, &changed.functions[&key], plan));
    let mut changed = (*p).clone();
    let worker_body = changed
        .functions
        .get_mut(&key)
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let Stmt::Let { init, .. } = &mut worker_body.stmts[second.ordinal()] else {
        panic!()
    };
    let ExprKind::Call { args, .. } = &mut init.kind else {
        panic!()
    };
    args[0].kind = ExprKind::Ident("x".into());
    assert!(!first.matches(&changed, &changed.functions[&key], plan));
    let mut changed = (*p).clone();
    let leaf = changed
        .functions
        .get_mut(&second.target)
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
    left.kind = ExprKind::Int(253);
    assert!(!first.matches(&changed, &changed.functions[&key], plan));
}

#[test]
fn cold_loads_rebuild_both_edges_instead_of_reusing_an_equal_shaped_plan() {
    use std::path::PathBuf;
    use wang_core::driver::Build;
    use wang_core::wanglib::{encode_for, open_bytes};
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let load = |text: &str| {
        let b = Build::from_checked(
            check(text).unwrap(),
            PathBuf::from("."),
            "serial_probe",
            "1.0.0",
        );
        let bytes = encode_for(&b, "server").unwrap();
        open_bytes(&bytes).unwrap().program
    };
    // Same IDs, types, capture count, masks and order of definitions.
    // Only the final arm's lexical use sequence differs.
    let a = load(SERIAL);
    let b = load(&SERIAL.replace("x + y + keep", "keep + y + x"));
    let one = verified(&a, "measure");
    let two = verified(&b, "measure");
    assert_eq!(one.sites, two.sites);
    let key = format!("m{}::measure", b.entry);
    for i in 0..2 {
        let child = one.child_site(one.sites[i].pc).unwrap();
        assert_eq!(
            child.live(),
            two.child_site(two.sites[i].pc).unwrap().live()
        );
        assert!(!child.matches(&b, &b.functions[&key], two));
    }
}
