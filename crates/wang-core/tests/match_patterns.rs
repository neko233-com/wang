use wang_core::{driver::build_sources, ownership};

fn reject(source: &str, code: &str, message: &str) {
    let files = [("main.wang".into(), source.to_string())];
    let errors = build_sources("main.wang", &files).expect_err("expected rejected match");
    assert!(errors.iter().any(|d| {
        d.span.is_some() && (code.is_empty() || d.code.as_deref() == Some(code))
            && d.message.contains(message)
    }), "{source}: {errors:?}");
}

#[test]
fn finite_cases_and_guards_have_actionable_diagnostics() {
    reject("enum Mode { Off = 0, On = 1 } fn main() { let m = match (Mode.On) { Mode.Off => 1 }; }",
        "E_MATCH_MISSING", "Mode.On");
    reject("fn main() { let m = match (true) { true if (true) => 1, false => 2 }; }",
        "E_MATCH_MISSING", "true");
    reject("fn main() { let m = match (1) { 1 => 2, 1 if (true) => 3, _ => 0 }; }",
        "E_MATCH_UNREACHABLE", "unreachable");
    reject("fn main() { let m = match (false) { true => 1, false => 2, _ => 3 }; }",
        "E_MATCH_UNREACHABLE", "unreachable");
    reject("enum A { K = 1 } enum B { K = 1 } fn main() { let m = match (A.K) { B.K => 1, _ => 2 }; }",
        "", "type mismatch");
    reject("fn main() { let m = match (1) { 0 if (3) => 1, _ => 2 }; }", "", "type mismatch");
    reject("fn main() { let m = match (1) { 0 => true, _ => 2 }; }", "", "type mismatch");
    reject("fn main() { let m = match (1) { _ => Io.Println(1) }; }", "E_MATCH_RESULT", "value");
    reject("fn main() { let n = 1; let m = match (1) { n => 1, _ => 0 }; }",
        "E_MATCH_PATTERN", "constant");
    reject("fn main() { let m = match (1, 2) { _ => 3 }; }", "", "exactly one subject");
}

#[test]
fn list_patterns_reject_invalid_shapes() {
    reject("fn main() { let m = match ([1]) { [.., ..] => 1 }; }", "", "only one");
    reject("fn main() { let m = match ([1]) { [1, ..] => 0 }; }", "E_MATCH_MISSING", "_");
    reject("fn main() { let m = match ([1]) { [1, ..] => 0, [1, 2] => 1, _ => 2 }; }",
        "E_MATCH_UNREACHABLE", "unreachable");
    reject("fn main() { let m = match (1) { [1] => 0, _ => 1 }; }",
        "E_MATCH_PATTERN", "array or list");
}

#[test]
fn nested_list_pattern_reports_missing_element_without_losing_later_arms() {
    use wang_core::{
        ast::{ExprKind, Item, MatchPattern, Stmt},
        parser::parse_file,
        SourceFile, Span,
    };
    let source = concat!(
        "\u{feff}fn classify(rows: [[int32]]) -> int32 {\r\n",
        "    return match (rows) { [[1, /* \u{1f43e} */ , 2], ..] => 7, _ => 0 };\r\n",
        "}\r\n",
        "fn tail() {}\r\n",
    );
    let (ast, errors) = parse_file(SourceFile::new("main.wang", source));
    assert_eq!(errors.len(), 1, "{errors:?}");
    let comma = source.find("*/ ,").unwrap() + 3;
    assert_eq!(errors[0].code.as_deref(), Some("E_MATCH_PATTERN_ELEMENT"));
    assert_eq!(errors[0].span, Some(Span::new(comma, comma + 1)));

    let [Item::Fn(classify), Item::Fn(tail)] = ast.items.as_slice() else { panic!("{ast:?}"); };
    assert_eq!(tail.name, "tail");
    let [Stmt::Return { value: Some(result), .. }] = classify.body.as_ref().unwrap().stmts.as_slice()
        else { panic!("{classify:?}"); };
    let ExprKind::Match { arms, .. } = &result.kind else { panic!("{result:?}"); };
    assert_eq!(arms.len(), 2);
    assert!(matches!(&arms[0].pattern, MatchPattern::Sequence { items, rest: Some(1) }
        if matches!(items.as_slice(), [MatchPattern::Sequence { items: inner, rest: None }] if inner.len() == 2)));
    assert!(matches!(&arms[1].pattern, MatchPattern::Any));

    let repaired = source.replace("*/ ,", "*/");
    build_sources("main.wang", &[("main.wang".into(), repaired)])
        .expect("the repaired nested pattern, suffix arm and trailing function all check");
}

#[test]
fn possible_moves_merge_after_all_arms() {
    let source = r#"
class Cell { n: int; }
fn main() {
    let before = new Cell { n: 2 };
    let after = match (true) { true => before, false => before };
    Io.Println(after.n);
    Io.Println(before.n);
}
"#;
    let program = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let problems = ownership::check(&program);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].code.as_deref(), Some("E_MOVE_USE"));
    assert_eq!(problems[0].span.unwrap().start as usize, source.rfind("before.n").unwrap());
}

#[test]
fn complementary_bool_sequence_heads_cover_only_the_nonempty_lengths() {
    use wang_core::{BufferHost, Vm};

    let source = r#"
fn classify(xs: [bool]) -> int {
    return match (xs) {
        [] => 0,
        [true, ..] => 1,
        [false, ..] => 2,
    };
}
fn main() {
    let empty: [bool] = [];
    Io.Println(classify(empty));
    Io.Println(classify([true, false]));
    Io.Println(classify([false]));
}
"#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "0\n1\n2\n");

    for (ty, patterns) in [
        ("[bool]", "[true, ..] => 1, [false, ..] => 2"),
        ("[bool]", "[] => 0, [true, ..] if (true) => 1, [false, ..] => 2"),
        ("[bool]", "[] => 0, [.., true] => 1, [false, ..] => 2"),
        ("[bool]", "[] => 0, [true, _, ..] => 1, [false, _, ..] => 2"),
        ("[int]", "[] => 0, [1, ..] => 1, [0, ..] => 2"),
    ] {
        let source = format!("fn f(xs: {ty}) -> int {{ return match (xs) {{ {patterns} }}; }}");
        reject(&source, "E_MATCH_MISSING", "non-exhaustive");
    }
    reject(
        "fn f(xs: [bool]) -> int { return match (xs) { [] => 0, [true, ..] => 1, [false, ..] => 2, _ => 3 }; }",
        "E_MATCH_UNREACHABLE",
        "unreachable match arm",
    );
}

#[test]
fn sequence_reachability_uses_the_union_before_the_match_is_complete() {
    for (ty, patterns) in [
        ("[bool]", "[true, ..] => 1, [false, ..] => 2, [_, ..] if (true) => 3, [] => 0"),
        ("List<bool>", "[false, ..] => 1, [true, ..] => 2, [.., true] => 3, [] => 0"),
        ("ReadOnlyList<int>", "[_, _] => 1, [_, _, _, ..] => 2, [_, .., 7] => 3, _ => 0"),
        ("[int]", "[.., _, _] => 1, [_] => 2, [_, ..] => 3, [] => 0"),
        ("[int]", "[.., _] => 1, [_, ..] => 2, [] => 0"),
    ] {
        let source = format!("fn f(xs: {ty}) -> int {{ return match (xs) {{ {patterns} }}; }}");
        reject(&source, "E_MATCH_UNREACHABLE", "unreachable match arm");
    }

    for (ty, patterns) in [
        ("[bool]", "[true, ..] if (false) => 1, [false, ..] => 2, [_, ..] => 3, [] => 0"),
        ("[bool]", "[true, ..] => 1, [false, ..] => 2, _ => 0"),
        ("[int]", "[_, _, _, ..] => 3, [_] => 1, [_, ..] => 2, [] => 0"),
        ("[int]", "[_, _] => 2, [_] => 1, [_, _, _, ..] => 3, [] => 0"),
    ] {
        let source = format!("fn f(xs: {ty}) -> int {{ return match (xs) {{ {patterns} }}; }}");
        build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
    }
}
