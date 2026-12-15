use std::path::Path;
use wang_core::{
    driver::build_sources,
    formatter::{format_source, validate_syntax},
    parser::parse_file,
    BufferHost, Diagnostic, SourceFile, Span, Vm,
};

const PROGRAM: &str = include_str!("../../../tests/parenthesized-conditions.test.wang");

fn parse(source: &str) -> Vec<Diagnostic> {
    parse_file(SourceFile::new("main.wang", source)).1
}

fn check_span(error: &Diagnostic, source: &str, keyword: &str, condition: &str) {
    let start = source.find(condition).unwrap();
    assert_eq!(error.code.as_deref(), Some("E_CONDITION_PARENS"));
    assert_eq!(error.span, Some(Span::new(start, start + condition.len())));
    let suggestion = format!("`{keyword} (condition) {{ ... }}`");
    assert!(error.message.contains(&suggestion), "{error:?}");
}

#[test]
fn rejects_bare_or_partially_grouped_conditions_at_the_entire_expression() {
    for (keyword, condition) in [
        ("if", "ready"),
        ("if", "probe()"),
        ("if", "(ok) && other"),
        ("if", "(ok) && (other)"),
        ("if", "(state).ready"),
        ("while", "!done"),
        ("while", "n < 3"),
        ("while", "(ok) || probe()"),
    ] {
        let source = format!(
            "\u{feff}fn main() {{\r\n    {keyword} /* 入口 */ {condition} /* 末尾 */ {{}}\r\n}}"
        );
        let errors = parse(&source);
        assert_eq!(errors.len(), 1, "{source}: {errors:?}");
        check_span(&errors[0], &source, keyword, condition);
    }
}

#[test]
fn driver_reports_each_bad_header_once_without_swallowing_an_else_or_body() {
    let src = "fn main() { if true {} else if (true) && (true) {} while false {} }";
    let errors = build_sources("main.wang", &[("main.wang".into(), src.into())])
        .err()
        .unwrap();
    assert_eq!(errors.len(), 3, "{errors:?}");
    check_span(&errors[0], src, "if", "true");
    check_span(&errors[1], src, "if", "(true) && (true)");
    check_span(&errors[2], src, "while", "false");
}

#[test]
fn nested_delimiters_comments_and_strings_do_not_end_the_condition() {
    let src = r#"fn main() {
        if /* ) */ (ok && probe(")(", true)) /* ( */ {
            while (
                (x || y) && !done
            ) {}
        } else if (match (ok) { true if (ready) => true, _ => false, }) {}
    }"#;
    let errors = parse(src);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn existing_guard_grouping_syntax_and_bool_type_diagnostics_survive() {
    for (src, expected) in [
        ("fn main() { if (ok {} }", "expected `)` after expression"),
        (
            "fn main() { let n = match (ok) { true if ready => 1, _ => 0, }; }",
            "expected `(` before match guard",
        ),
    ] {
        let errors = parse(src);
        assert!(errors.iter().any(|e| e.message.contains(expected)), "{errors:?}");
        assert!(errors
            .iter()
            .all(|e| e.code.as_deref() != Some("E_CONDITION_PARENS")));
    }
    let src = "fn main() { if ((4)) {} }";
    let errors = build_sources("main.wang", &[("main.wang".into(), src.into())])
        .err()
        .unwrap();
    let start = src.find('4').unwrap();
    assert!(errors.iter().any(|e| {
        e.message.contains("expected `bool`") && e.span == Some(Span::new(start, start + 1))
    }), "{errors:?}");
}

#[test]
fn formatter_validates_files_and_implicit_or_explicit_main_scripts_before_editing() {
    for (name, bad, good) in [
        ("main.wang", "fn main() { if true {} }", "fn main() { if (true) {} }"),
        ("a.script.wang", "while false {}", "while (false) {}"),
        ("b.script.wang", "fn main() { if false {} }", "fn main() { if (false) {} }"),
    ] {
        let path = Path::new(name);
        let error = validate_syntax(path, bad).unwrap_err();
        assert!(error.contains("wrap the entire"), "{error}");
        validate_syntax(path, good).unwrap();
    }
}

#[test]
fn format_roundtrip_preserves_nested_conditions_and_short_circuiting() {
    let path = Path::new("main.wang");
    let uneven = PROGRAM.replacen("    while (", " while (", 1);
    validate_syntax(path, &uneven).unwrap();
    let formatted = format_source(&uneven);
    assert!(formatted.changed);
    assert_eq!(formatted.text, PROGRAM);
    validate_syntax(path, &formatted.text).unwrap();
    assert!(!format_source(&formatted.text).changed);
    let project = build_sources("main.wang", &[("main.wang".into(), formatted.text)]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "1112\n7\n");
}

// The caller may supply a UTF-8 manifest of repository-relative paths from
// the pinned tree. Do not spawn Git or walk a checkout with generated files.
#[test]
fn shipped_sources_have_no_stranded_bare_conditions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let manifest = match std::env::var_os("WANG_CONDITION_INVENTORY") {
        Some(path) => std::fs::read_to_string(path).unwrap(),
        None => [
            "benchmarks/projects/m1/main.wang",
            "crates/wang-cli/templates/extension/lib.wang.in",
            "crates/wang-core/stdlib/bigint.wang",
            "crates/wang-core/tests/support/checked_arena_aliases.wang.txt",
            "ergonomics/newcomer/gizmo_drag.wang",
            "examples/async.wang",
            "scripts/json-field.script.wang",
            "selfhost/back/c.wang",
            "tests/parenthesized-conditions.test.wang",
            "tools/progress/src/main.wang",
        ]
        .join("\n"),
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut other = Vec::new();
    let mut failures = Vec::new();
    for name in manifest.trim_start_matches('\u{feff}').lines() {
        assert!([".wang", ".wang.in", ".wang.txt"]
            .iter()
            .any(|&suffix| name.ends_with(suffix)));
        assert!(seen.insert(name), "duplicate path {name}");
        let path = root.join(name).canonicalize().unwrap();
        assert!(path.starts_with(&root), "outside checkout: {name}");
        let text = std::fs::read_to_string(path).unwrap();
        if name.ends_with(".script.wang") {
            validate_syntax(Path::new(name), &text).unwrap();
            continue;
        }
        let (_, errors) = parse_file(SourceFile::new(name, text));
        if !errors.is_empty() {
            other.push(name);
        }
        for err in errors {
            if err.code.as_deref() == Some("E_CONDITION_PARENS") {
                failures.push(err.render());
            }
        }
    }
    assert!(!seen.is_empty());
    println!(
        "condition inventory: {} files; parser diagnostics: {other:?}",
        seen.len()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
