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


const NESTED_NONE: &str = include_str!("../../../tests/fixtures/checked-nested-option-none.wang");

#[test]
fn checked_nested_empty_option_uses_one_split_layout_and_preserves_effect_order() {
    use wang_core::{
        ast::Expr,
        checker::Res,
        types::{InlineSum, InlineVariant, SumCarrier, SumPayload, SumWidth},
        BufferHost, CheckedProject, Type, Vm,
    };
    fn check_tree(program: &CheckedProject, expr: &Expr, layout: InlineSum) -> (usize, usize) {
        assert_eq!(program.types[expr.id as usize], layout.ty());
        if let Some(plan) = MatchPlan::checked(expr, &program.resolutions) {
            assert!(matches!(program.resolutions[expr.id as usize], Res::None));
            assert_eq!(program.types[plan.subject.id as usize], Type::Bool);
            let mut counts = (1, 0);
            for arm in plan.arms() {
                if let Some(guard) = arm.guard {
                    assert_eq!(program.types[guard.id as usize], Type::Bool);
                }
                let (matches, empty) = check_tree(program, arm.result, layout);
                counts.0 += matches;
                counts.1 += empty;
            }
            counts
        } else {
            assert!(matches!(program.resolutions[expr.id as usize],
                Res::InlineSum { variant: InlineVariant::None, layout: actual } if actual == layout));
            (0, 1)
        }
    }

    let project = build_sources("main.wang", &[("main.wang".into(), NESTED_NONE.into())]).unwrap();
    let wide = InlineSum::Option(SumPayload::Unsigned(SumWidth::W64));
    assert_eq!(wide.carrier(), SumCarrier::SplitU64);
    let body = executable_body(&project, &project.functions["m0::choose"]).unwrap().unwrap();
    let Statement::Bind { init, .. } = &body.instructions[0].op else { panic!("inferred match"); };
    assert_eq!(project.types[init.id as usize], wide.ty());
    let arms: Vec<_> = MatchPlan::checked(init, &project.resolutions).unwrap().arms().collect();
    let [empty, present] = arms.as_slice() else { panic!("two enclosing arms"); };
    assert_eq!(check_tree(&project, empty.result, wide), (2, 4));
    assert_eq!(project.types[present.result.id as usize], wide.ty());
    assert!(matches!(project.resolutions[present.result.id as usize],
        Res::InlineSum { variant: InlineVariant::Some, layout } if layout == wide));

    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "0\n1234\n0\n123\n0\n12\n18446744073709551615\n15\n");
}

#[test]
fn nested_option_holes_do_not_retype_concrete_or_unbounded_results() {
    let fails = |source: &str| {
        let errors = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
        assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_OPTION_CONTEXT")), "{source}: {errors:?}");
    };
    let enclosing = |leaf: &str| format!(r#"
        fn f(flag:bool, word:uint64) -> Option<uint64> {{
            let absent: Option<bool> = Option.None();
            let value = match (flag) {{
                true => match (flag) {{ true => {leaf}, false => Option.None() }},
                false => Option.Some(word),
            }};
            return value;
        }}
    "#);
    for leaf in ["absent", "Option.None() as Option<bool>", "Option.Some(true)"] {
        fails(&enclosing(leaf));
    }
    let conflicting = r#"
        fn f(n: int32, a: uint32, b: uint64) {
            let value = match (n) {
                0 => match (true) { true => Option.None(), false => Option.None() },
                1 => Option.Some(a),
                _ => Option.Some(b),
            };
        }
    "#;
    fails(conflicting);

    let nested = |depth| {
        let mut subtree = "Option.None()".to_owned();
        for _ in 0..depth {
            subtree = format!("match (flag) {{ true => {subtree}, false => Option.None() }}");
        }
        format!("fn f(flag:bool, word:uint64) -> Option<uint64> {{ let value = match (flag) {{
            true => {subtree}, false => Option.Some(word) }}; return value; }}")
    };
    build_sources("main.wang", &[("main.wang".into(), nested(15))]).unwrap();
    fails(&nested(16));

    let aliased = r#"
        import "empty.wang" as Option;
        import "present.wang" as producer;
        fn f(flag:bool, n:uint64) {
            let value = match (flag) {
                true => match (flag) { true => Option.None(), false => Option.None() },
                false => producer.Present(n),
            };
        }
    "#;
    let issues = build_sources("main.wang", &[
        ("main.wang".into(), aliased.into()),
        ("empty.wang".into(), "pub fn None() -> Option<bool> { return Option.None(); }".into()),
        ("present.wang".into(), "pub fn Present(n:uint64) -> Option<uint64> { return Option.Some(n); }".into()),
    ]).unwrap_err();
    assert!(issues.iter().any(|d| d.code.as_deref() == Some("E_OPTION_CONTEXT")), "{issues:?}");
}
