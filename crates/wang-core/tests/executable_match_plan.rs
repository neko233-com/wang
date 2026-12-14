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


#[test]
fn match_none_arms_keep_one_exact_layout_and_the_original_plan_order() {
    use wang_core::checker::Res;
    use wang_core::types::{InlineFamily, InlineSum, InlineVariant, SumCarrier, SumPayload, SumWidth};

    let source = include_str!("../../../tests/l02-option-match-inference.test.wang");
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let ordinary = InlineSum::Option(SumPayload::Signed(SumWidth::W32));
    let wide = InlineSum::Option(SumPayload::Signed(SumWidth::W64));
    let fallback = InlineFamily::Option.default_layout();
    assert_eq!(ordinary.carrier(), SumCarrier::Packed { tag_mask: 1u64 << 32 });
    assert_eq!(wide.carrier(), SumCarrier::SplitU64);

    for (name, expected, absent_at, guard_at) in [
        ("none_first", ordinary, &[0][..], Some(0)),
        ("some_first", ordinary, &[1][..], Some(1)),
        ("typed_sibling", ordinary, &[0][..], None),
        ("wide_sibling", wide, &[0][..], None),
        ("all_none", fallback, &[0, 1][..], None),
    ] {
        let function = checked.functions.values().find(|function| function.name == name).unwrap();
        let block = executable_body(&checked, function).unwrap().unwrap();
        let Statement::Bind { init, .. } = &block.instructions[0].op else {
            panic!("expected {name} match result binding");
        };
        let plan = MatchPlan::lower(init).unwrap();
        assert_eq!(checked.types[init.id as usize], expected.ty(), "{name} result");
        for (index, arm) in plan.arms().enumerate() {
            assert_eq!(arm.guard.is_some(), guard_at == Some(index), "{name} order");
            let id = arm.result.id as usize;
            assert_eq!(checked.types[id], expected.ty(), "{name} arm {index}");
            if absent_at.contains(&index) {
                assert!(matches!(
                    checked.resolutions[id],
                    Res::InlineSum { variant: InlineVariant::None, layout } if layout == expected
                ), "{name} arm {index} must keep the same layout in its constructor");
            }
        }
    }
}

#[test]
fn match_none_context_does_not_coerce_other_values_or_change_fallback() {
    for source in [
        "fn main() { let v: int32 = 7; let p = match (true) { true => Option.Some(true), false => Option.Some(v) }; }",
        "fn main() { let a: int32 = 7; let b: int64 = 8; let p = match (0) { 0 => Option.None(), 1 => Option.Some(a), _ => Option.Some(b) }; }",
        "fn main() { let v: int32 = 7; let absent = Option.None(); let p = match (true) { true => absent, false => Option.Some(v) }; }",
        "fn f() -> Option<int32> { let p = match (true) { true => Option.None(), false => Option.None() }; return p; }",
    ] {
        let errors = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
        assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_OPTION_CONTEXT")), "{source}: {errors:?}");
    }

    let explicit = "fn main() { let p: Option<int32> = match (true) { true => Option.None(), false => Option.Some(true) }; }";
    let errors = build_sources("main.wang", &[("main.wang".into(), explicit.into())]).unwrap_err();
    assert!(errors.iter().any(|error| error.message.contains("expected `int32`, found `bool`")), "{errors:?}");

    let standalone = "fn flag() -> Option<bool> { let p = Option.None(); return p; }";
    assert!(build_sources("main.wang", &[("main.wang".into(), standalone.into())]).is_ok());
    let alias = "import \"ordinary.wang\" as Option; fn value() -> int32 { let x = match (true) { true => Option.None(), false => 3 }; return x; }";
    assert!(build_sources("main.wang", &[
        ("main.wang".into(), alias.into()),
        ("ordinary.wang".into(), "pub fn None() -> int32 { return 81; }".into()),
    ]).is_ok());
    let alias = "import \"ordinary.wang\" as Option; import \"present.wang\" as ordinary; fn main() { let x = match (true) { true => Option.None(), false => ordinary.value() }; }";
    let errors = build_sources("main.wang", &[
        ("main.wang".into(), alias.into()),
        ("ordinary.wang".into(), "pub fn None() -> Option<bool> { return Option.None(); }".into()),
        ("present.wang".into(), "pub fn value() -> Option<int32> { return Option.Some(7); }".into()),
    ]).unwrap_err();
    assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_OPTION_CONTEXT")), "{errors:?}");
}

#[test]
fn malformed_option_match_retains_constructor_and_guard_diagnostics() {
    let bad_call = "fn f(flag: bool, input: int32) -> Option<int32> { let x = match (flag) { true => Option.None(1), false => Option.Some(input) }; return x; }";
    let errors = build_sources("main.wang", &[("main.wang".into(), bad_call.into())]).unwrap_err();
    assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_OPTION_CONSTRUCTOR")), "{errors:?}");

    let bad_guard = "fn f(flag: bool, input: int32) -> Option<int32> { let x = match (flag) { true if (7) => Option.None(), true => Option.None(), false => Option.Some(input) }; return x; }";
    let errors = build_sources("main.wang", &[("main.wang".into(), bad_guard.into())]).unwrap_err();
    assert!(errors.iter().any(|error| error.message.contains("expected `bool`")), "{errors:?}");
    assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_OPTION_CONTEXT")), "{errors:?}");
}
