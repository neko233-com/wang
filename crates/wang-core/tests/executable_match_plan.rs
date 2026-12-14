use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, MatchPlan, PatternIndex, PatternLength, PatternPlan, Statement};

#[test]
fn structural_plan_explicitly_skips_wildcards_and_separates_ends() {
    let source = "fn main() { let result = match ([1, 2, 9]) { [1, _, .., 9] => 7, _ => 0 }; }";
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let function = &checked.functions[&checked.main_key().unwrap()];
    let block = executable_body(&checked, function).unwrap().unwrap();
    let Statement::Bind { init, .. } = &block.instructions[0].op else {
        panic!("expected match result binding");
    };
    let plan = MatchPlan::lower(init).unwrap();
    let first = plan.arms().next().unwrap();
    let PatternPlan::Sequence(pattern) = first.pattern else {
        panic!("expected sequence");
    };
    assert_eq!(pattern.length(), PatternLength::AtLeast(3));
    assert!(!pattern.length().accepts(2));
    assert!(pattern.length().accepts(3));
    let positions: Vec<_> = pattern.parts().map(|(position, _)| position).collect();
    assert_eq!(positions, [PatternIndex::FromStart(0), PatternIndex::FromEnd(1)]);
    assert_eq!(positions[1].resolve(3), Some(2));
    assert_eq!(positions[1].resolve(5), Some(4));
    assert!(plan.arms().last().unwrap().is_fallback());
}

#[test]
fn no_match_plan_is_executed_for_non_exhaustive_or_invalid_patterns() {
    for (source, code) in [
        (
            "fn main() { let value = match (true) { true if (false) => 1, false => 2 }; }",
            "E_MATCH_MISSING",
        ),
        (
            "fn main() { let value = match (true) { [1] => 1, _ => 2 }; }",
            "E_MATCH_PATTERN",
        ),
        (
            "fn main() { let value = match (true) { _ => 1, false => 2 }; }",
            "E_MATCH_UNREACHABLE",
        ),
    ] {
        let errors = build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap_err();
        assert!(errors.iter().any(|e| e.code.as_deref() == Some(code)), "{errors:?}");
    }
}
