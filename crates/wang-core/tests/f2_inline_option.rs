use std::sync::Arc;
use wang_core::{
    driver::build_sources,
    types::{InlineFamily, InlineVariant},
    value::{values_equal, InlineSumValue, Value},
    BufferHost, CheckedProject, Diagnostic, Vm,
};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn rejects(source: &str, code: &str) {
    let issues = checked(source).expect_err(source);
    assert!(
        issues.iter().any(|d| d.code.as_deref() == Some(code)),
        "{source}\nexpected {code}: {issues:?}",
    );
}

#[test]
fn all_three_values_and_unrelated_checked_take_execute() {
    let program = checked(include_str!("../../../tests/f2-inline-option.test.wang")).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "option bool passed\n");
}

#[test]
fn optional_encoding_is_inline_and_canonical() {
    let layout = InlineFamily::Option.default_layout();
    let none = InlineSumValue::new(layout, InlineVariant::None, None).unwrap();
    assert_eq!(none.bits(), 0);
    assert!(none.payload().is_none());
    for (boolean, expected) in [(false, 2), (true, 3)] {
        let original = Value::Bool(boolean);
        let some = InlineSumValue::new(layout, InlineVariant::Some, Some(&original)).unwrap();
        assert_eq!(some.bits(), expected);
        assert!(values_equal(&some.payload().unwrap(), &original));
    }
}

#[test]
fn match_requires_both_variants_unguarded_and_binding_is_arm_local() {
    for source in [
        "fn f(v: Option<bool>) -> bool { return match (v) { Option.Some(x) => x }; }",
        "fn f(v: Option<bool>) -> bool { return match (v) { Option.Some(x) if (x) => true, Option.None() => false }; }",
    ] {
        rejects(source, "E_MATCH_MISSING");
    }
    rejects("fn f(v: Option<bool>) -> bool { return match (v) { Option.Some(_) => false, Option.Some(x) => x, Option.None() => false }; }", "E_MATCH_UNREACHABLE");
    rejects(
        "fn f() -> bool { return match (true) { Option.Some(_) => true, _ => false }; }",
        "E_MATCH_PATTERN",
    );
    rejects("class Cell { value: int32; } fn f(cell: Cell) -> bool { return match (Option.Some(true)) { Option.Some(cell) => cell, Option.None() => false }; }", "E_OPTION_PATTERN_SHADOW");
    rejects("class Cell { value: int32; } fn f(var cell: Cell) -> bool { return match (Option.Some(true)) { Option.Some(cell) => cell, Option.None() => false }; }", "E_OPTION_PATTERN_SHADOW");
    let source = "fn f(v: Option<bool>) -> bool { let r = match (v) { Option.Some(payload) => payload, Option.None() => false }; return payload; }";
    assert!(checked(source)
        .unwrap_err()
        .iter()
        .any(|d| d.message.contains("unknown variable `payload`")));
}

#[test]
fn unsupported_option_shapes_are_rejected_before_either_backend() {
    for source in [
        "fn f() -> Option<int64> { return Option.Some(false); }",
        "fn f() -> Option<Option<bool>> { return Option.None(); }",
    ] {
        rejects(source, "E_OPTION_PAYLOAD");
    }
    rejects(
        "fn f() { let x = Option.None(true); }",
        "E_OPTION_CONSTRUCTOR",
    );
    for source in [
        "var x: Option<bool>;",
        "hot var x: Option<bool> = Option.None();",
        "let x = Option.Some(false);",
        "class C { field: Option<bool>; }",
        "extern fn f(x: Option<bool>);",
        "async fn f(x: Option<bool>) {}",
        "fn id<T>(value: T) -> T { return value; } fn f() { let a = id(Option.None()); }",
        "fn f() { let x = [Option.None()]; }",
        "fn f(v: [Option<bool>]) {}",
        "fn f(v: List<Option<bool>>) {}",
        "fn f() { let x: any = Option.None(); }",
        "fn f() -> any { return Option.None(); }",
        "fn f() { let a = Option.None(); ToString(a); }",
        "fn f() { let a = Option.None(); Io.Println(\"{a}\"); }",
        "fn f(x: Option<bool>) {} fn main() { wang func f(Option.None()); }",
        "fn f() -> Option<bool> { return Option.None(); } fn main() { let x = f; }",
    ] {
        rejects(source, "E_OPTION_CONTEXT");
    }
    let cast = checked("fn f(a: any) -> Option<bool> { return a as Option<bool>; }").unwrap_err();
    assert!(cast.iter().any(|d| d.message.contains("cannot cast")));
}

#[test]
fn preexisting_named_enum_and_import_alias_are_not_reserved() {
    let source = r#"
import "component.wang" as Option;
enum Choice { None = 1, Some = 2 }
fn choose(v: Choice) -> int32 {
    return match (v) { Choice.None => 1, Choice.Some => 2 };
}
fn main() { Io.Println(Option.Some(choose(Choice.None))); }
"#;
    let program = build_sources(
        "main.wang",
        &[
            ("main.wang".into(), source.into()),
            (
                "component.wang".into(),
                "pub fn Some(value: int32) -> int32 { return value + 7; }".into(),
            ),
        ],
    )
    .unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "8\n");
    checked("enum Option { None = 1, Some = 2 } fn f(v: Option) -> int32 { return match(v) { Option.None => 1, Option.Some => 2 }; }").unwrap();
}
