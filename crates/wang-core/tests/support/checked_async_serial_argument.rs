//! The choice is in the second argument, never in either delivery edge.
use super::{check, executable_body, verified, ExprKind, Stmt, Type, TYPED_ASYNC_ENABLED};
use wang_core::ast::MatchPattern;

const CHOICE: &str = include_str!("typed_async_serial_argument.wang.txt");

#[test]
fn s31_choice_keeps_both_arm_reads_live_only_across_the_first_cut() {
    if !TYPED_ASYNC_ENABLED {
        assert!(check(CHOICE).is_err());
        return;
    }
    let reversed = CHOICE.replace("true => 63", "false => 63").replace("false => 84", "true => 84");
    for text in [CHOICE, &reversed] {
        let p = check(text).unwrap();
        let plan = verified(&p, "measure");
        let (pc1, pc2) = (plan.sites[0].pc, plan.sites[1].pc);
        let a = plan.child_site(pc1).unwrap();
        let b = plan.child_site(pc2).unwrap();
        let edge = plan.child_edge(pc1, pc2).unwrap();
        assert_eq!((a.ordinal(), b.ordinal()), (5, 10));
        assert_eq!((a.live_mask(), b.live_mask()), (31, 7));
        assert_eq!((edge.carry_mask, edge.kill_mask, edge.birth_mask), (1, 30, 6));
        assert_eq!(a.live_at(3).unwrap().binding, "upper");
        assert_eq!(a.live_at(4).unwrap().binding, "lower");
        assert!(b.live().iter().all(|v| v.binding != "upper" && v.binding != "lower"));
        let body = executable_body(&p, &p.functions["m0::measure"]).unwrap().unwrap();
        let arg = b.argument(body).unwrap();
        let ExprKind::Match { subject, arms } = &arg.kind else { panic!() };
        assert_ne!(arg.id, b.match_id());
        assert_eq!(p.types[subject.id as usize], Type::Bool);
        assert_eq!(arms.len(), 2);
        assert!(arms.iter().all(|a| a.guard.is_none()));
    }

    // No arithmetic, output name, particular predicate, ordering or leaf is a grant.
    let renamed = CHOICE
        .replace("measure", "decide")
        .replace("scale", "next_value")
        .replace("x > 20", "good")
        .replace("63 / upper", "x")
        .replace("84 / lower", "keep");
    let p = check(&renamed).unwrap();
    let plan = verified(&p, "decide");
    assert_eq!((plan.sites[0].incoming_mask, plan.sites[1].incoming_mask), (7, 7));
}

#[test]
fn s31_choice_rejects_other_entry_points_unproved_operands_and_pattern_fallbacks() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        ("ratio(delta)", "ratio(match (old) { true => upper, false => lower })"),
        ("false => 84", "_ => 84"),
        ("true => 63", "true if (old) => seed, true => 63"),
        ("84 / lower", "match (old) { true => x, false => seed }"),
        ("84 / lower", "echo(lower)"),
        ("x > 20", "echo(x) > 20"),
        ("x > 20", "out.TrySend(x)"),
        ("let upper:", "var upper:"),
        ("let second =", "return; let second ="),
        ("await second;", "await first;"),
        ("let two =", "let extra = scale(x); let two ="),
    ] {
        let changed = CHOICE.replace(old, new);
        assert_ne!(changed, CHOICE);
        let text = format!("fn echo(n: int32) -> int32 {{ return n; }}\n{changed}");
        let errors = check(&text).unwrap_err();
        assert!(
            errors.iter().any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN")
                && e.span.is_some()),
            "{new}: {errors:?}"
        );
    }
    // Ordinary match checking may reject these before async flow analysis.
    for (old, new) in [
        ("false => 84", "true => 84"),
        ("84 / lower", "ratio(lower)"),
        ("84 / lower", "one"),
        ("84 / lower", "false"),
    ] {
        assert!(check(&CHOICE.replace(old, new)).is_err(), "{new}");
    }
}

#[test]
fn s31_choice_overflow_blames_the_eleventh_use_in_the_other_arm() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    // At the argument: delta, old, keep, upper and six extras. The next
    // lexical read is lower, even though the sample selects the true arm.
    let mut declarations = String::new();
    let mut sum = String::from("63 / upper");
    for i in 0..6 {
        declarations.push_str(&format!("let v{i}: int32 = seed;\n    "));
        sum.push_str(&format!(" + v{i}"));
    }
    let text = CHOICE
        .replace("\r\n", "\n")
        .replace("let first =", &format!("{declarations}let first ="))
        .replace("x > 20", "x > keep")
        .replace("63 / upper", &sum);
    let at = text.find("84 / lower").unwrap() + "84 / ".len();
    let errors = check(&text).unwrap_err();
    assert!(errors.iter().any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN")
        && e.message.contains("first await")
        && e.span.is_some_and(|s| s.start as usize == at && s.end as usize == at + 5)),
        "{errors:?}");
}

#[test]
fn s31_choice_reproves_truth_order_and_arm_identities_in_source_and_cold_graphs() {
    use std::path::PathBuf;
    use wang_core::driver::Build;
    use wang_core::wanglib::{encode_for, open_bytes};
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let load = |text: &str| {
        let b = Build::from_checked(check(text).unwrap(), PathBuf::from("."), "choice", "1.0.0");
        open_bytes(&encode_for(&b, "server").unwrap()).unwrap().program
    };
    let a = load(CHOICE);
    let plan = verified(&a, "measure");
    let second = plan.child_site(plan.sites[1].pc).unwrap();
    for source in [
        CHOICE.replace("63 / upper", "63 / lower").replace("84 / lower", "84 / upper"),
        CHOICE.replace("true => 63", "false => 63").replace("false => 84", "true => 84"),
    ] {
        let b = load(&source);
        let next = verified(&b, "measure");
        assert_eq!(plan.sites, next.sites);
        for site in &plan.sites {
            let old = plan.child_site(site.pc).unwrap();
            let new = next.child_site(site.pc).unwrap();
            assert_eq!(old.live(), new.live());
            assert_eq!(old.producer, new.producer);
            assert!(!old.matches(&b, &b.functions["m0::measure"], next));
        }
    }
    for change in 0..3 {
        let mut stale = (*a).clone();
        let body = stale.functions.get_mut("m0::measure").unwrap().body.as_mut().unwrap();
        let Stmt::Let { init, .. } = &mut body.stmts[second.ordinal()] else { panic!() };
        let ExprKind::Call { args, .. } = &mut init.kind else { panic!() };
        let ExprKind::Match { arms, .. } = &mut args[0].kind else { panic!() };
        match change {
            0 => {
                let MatchPattern::Constant(test) = &mut arms[0].pattern else { panic!() };
                test.kind = ExprKind::Bool(false);
            }
            1 => arms[1].result.id = arms[0].result.id,
            _ => arms.swap(0, 1),
        }
        for site in &plan.sites {
            assert!(!plan.child_site(site.pc).unwrap().matches(
                &stale, &stale.functions["m0::measure"], plan
            ));
        }
    }
}
