//! Checked proof falsifiers; mutate an otherwise typed shape only in this test.
use super::*;
use crate::driver::build_sources;
use crate::ir::{executable_body, Statement};

#[test]
fn checked_bool_tail_requires_literal_unconditional_complement_and_actual_final_position() {
    let source = r#"
fn route(flag: bool, gate: bool) -> int {
    return match (flag) { true if (gate) => 10, true => 20, false => 30 };
}
"#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let function = &project.functions[&format!("m{}::route", project.entry)];
    let body = executable_body(&project, function).unwrap().unwrap();
    let Statement::Return(Some(original)) = &body.instructions[0].op else {
        panic!("expected checked return");
    };
    let result = &project.types[original.id as usize];

    let raw = MatchPlan::lower(original).unwrap();
    assert!(!raw.arms().last().unwrap().is_fallback());
    let generic = MatchPlan::checked(original, &project.resolutions).unwrap();
    assert!(matches!(
        generic.arms().last().unwrap().pattern,
        PatternPlan::Constant(Expr {
            kind: ExprKind::Bool(false),
            ..
        })
    ));
    let exact = raw.exact_scalar(&project.types, result).unwrap();
    assert!(exact.arms().last().unwrap().is_fallback());
    assert_eq!(exact.arms().count(), 3);
    assert!(exact.arms().next().unwrap().guard.is_some());
    assert!(exact
        .exact_scalar(&project.types, result)
        .unwrap()
        .arms()
        .last()
        .unwrap()
        .is_fallback());

    let admitted = |expr| {
        MatchPlan::lower(expr)
            .unwrap()
            .exact_scalar(&project.types, result)
            .is_some()
    };

    let mut only_guarded = original.clone();
    let ExprKind::Match { arms, .. } = &mut only_guarded.kind else {
        panic!("checked match")
    };
    arms.remove(1);
    assert!(
        !admitted(&only_guarded),
        "guarded complement cannot prove coverage"
    );

    let mut guarded_tail = original.clone();
    let ExprKind::Match { arms, .. } = &mut guarded_tail.kind else {
        panic!("checked match")
    };
    let guard = arms[0].guard.clone();
    arms[2].guard = guard;
    assert!(
        !admitted(&guarded_tail),
        "a guarded final literal is not unconditional"
    );

    let mut not_final = original.clone();
    let ExprKind::Match { arms, .. } = &mut not_final.kind else {
        panic!("checked match")
    };
    let subsequent = arms[0].clone();
    arms.push(subsequent);
    assert!(
        !admitted(&not_final),
        "a proved opposite literal cannot truncate later arms"
    );

    let mut dynamic_pattern = original.clone();
    let ExprKind::Match { subject, arms } = &mut dynamic_pattern.kind else {
        panic!("checked match")
    };
    arms[1].pattern = MatchPattern::Constant(subject.as_ref().clone());
    assert!(
        !admitted(&dynamic_pattern),
        "a typed Bool expression is not a literal coverage proof"
    );

    let guarded_source = "fn route(flag: bool, gate: bool) -> int { return match (flag) { true if (gate) => 10, false => 30 }; }";
    let diagnostics =
        build_sources("main.wang", &[("main.wang".into(), guarded_source.into())]).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|error| error.code.as_deref() == Some("E_MATCH_MISSING")),
        "{diagnostics:?}"
    );
}
