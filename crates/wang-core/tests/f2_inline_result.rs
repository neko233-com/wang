use std::sync::Arc;
use wang_core::{
    driver::build_sources,
    types::{InlineFamily, InlineVariant},
    value::{InlineSumValue, Value},
    BufferHost, CheckedProject, Diagnostic, Vm,
};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn rejects(source: &str, code: &str) {
    let issues = checked(source).expect_err(source);
    assert!(
        issues.iter().any(|d| d.code.as_deref() == Some(code)),
        "{source}: {issues:?}"
    );
}

#[test]
fn checked_wang_recoverable_branch_and_signed_result_execute() {
    let program = checked(include_str!("../../../tests/F2InlineResult.test.wang")).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "result int32 passed\n");
}

#[test]
fn result_and_option_share_a_tag_above_low_unboxed_payload() {
    let layout = InlineFamily::Result.default_layout();
    for payload in [i32::MIN, -1, 0, 1, i32::MAX] {
        let input = Value::Int(i64::from(payload));
        let ok = InlineSumValue::new(layout, InlineVariant::Ok, Some(&input)).unwrap();
        let err = InlineSumValue::new(layout, InlineVariant::Err, Some(&input)).unwrap();
        assert_eq!(ok.payload().unwrap().as_i64(), Some(i64::from(payload)));
        assert_eq!(err.payload().unwrap().as_i64(), Some(i64::from(payload)));
        assert_eq!(
            (ok.variant(), err.variant()),
            (InlineVariant::Ok, InlineVariant::Err)
        );
        assert_eq!(ok.bits(), u64::from(payload as u32));
        assert_eq!(ok.bits() ^ err.bits(), 1 << 32);
    }
}

#[test]
fn result_match_requires_both_unconditional_tags_and_binding_is_local() {
    for source in [
        "fn f(v: Result<int32,int32>) -> int32 { return match(v) { Result.Ok(x) => x }; }",
        "fn f(v: Result<int32,int32>) -> int32 { return match(v) { Result.Ok(x) => x, Result.Error(y) if(y<0) => y }; }",
    ] {
        rejects(source, "E_MATCH_MISSING");
    }
    rejects("fn f(v: Result<int32,int32>) -> int32 { return match(v) { Result.Ok(_) => 4, Result.Error(_) => 7, Result.Error(x) => x }; }", "E_MATCH_UNREACHABLE");
    rejects(
        "fn f(v: Option<bool>) -> int32 { return match(v) { Result.Ok(x) => x, _ => 0 }; }",
        "E_MATCH_PATTERN",
    );
    rejects("class T { id: int32; } fn f(var used: T, r: Result<int32,int32>) -> int32 { return match(r) { Result.Ok(used) => used, Result.Error(e) => e }; }", "E_RESULT_PATTERN_SHADOW");
    let outside = checked("fn f(r: Result<int32,int32>) -> int32 { let a = match(r) { Result.Ok(x) => x, Result.Error(e) => e }; return x; }").unwrap_err();
    assert!(outside
        .iter()
        .any(|d| d.message.contains("unknown variable `x`")));
}

#[test]
fn widths_and_boundaries_reject_wrong_payloads_without_boxing() {
    rejects(
        "fn f() -> Result<float64, int32> { return Result.Ok(0); }",
        "E_RESULT_PAYLOAD",
    );
    rejects(
        "fn f() -> Result<int32, Option<bool>> { return Result.Error(0); }",
        "E_RESULT_PAYLOAD",
    );
    rejects("fn f() { let r = Result.Error(); }", "E_RESULT_CONSTRUCTOR");
    for source in [
        "fn f() { let r = Result.Ok(2147483648); }",
        "fn f() { let r = Result.Error(-2147483649); }",
    ] {
        assert!(checked(source)
            .unwrap_err()
            .iter()
            .any(|d| d.message.contains("does not fit")));
    }
    for source in [
        "let global: Result<int32,int32> = Result.Ok(0);",
        "class T { v: Result<int32,int32>; }",
        "extern fn f(x: Result<int32,int32>);",
        "async fn f() { let r = Result.Ok(0); }",
        "fn f() { let erased: any = Result.Error(0); }",
        "fn f() { let packed = [Result.Ok(0)]; }",
        "fn f(v: Channel<Result<int32,int32>>) {}",
        "fn g(x: Result<int32,int32>) {} fn f() { wang func g(Result.Error(0)); }",
    ] {
        rejects(source, "E_RESULT_CONTEXT");
    }
}

#[test]
fn custom_enum_with_enum_prefix_keeps_unparenthesized_variants() {
    checked("enum EnumResult { Ok = 0, Err = 1 } fn f(v: EnumResult) -> int32 { return match(v) { EnumResult.Ok => 1, EnumResult.Err => 0 }; }").unwrap();
    checked("enum EnumResult { Ok = 0, Error = 1 } fn f(v: EnumResult) -> int32 { return match(v) { EnumResult.Ok => 1, EnumResult.Error => 0 }; }").unwrap();
}

#[test]
fn builtin_result_uses_error_and_rejects_removed_err() {
    checked("fn f(v: int32) -> Result<int32,int32> { if (v < 0) { return Result.Error(v); } return Result.Ok(v); } fn g(r: Result<int32,int32>) -> int32 { return match(r) { Result.Ok(x) => x, Result.Error(e) => e }; }").unwrap();
    for source in [
        "fn f() -> Result<int32,int32> { return Result.Err(0); }",
        "fn f() { let r = Result.Err; }",
        "fn f(r: Result<int32,int32>) -> int32 { return match(r) { Result.Ok(x) => x, Result.Err(e) => e }; }",
        "fn f(r: Result<int32,int32>) -> int32 { return match(r) { Result.Ok(x) => x, Result.Err => 0 }; }",
    ] {
        rejects(source, "E_RESULT_ERR_REMOVED");
    }
    let issues = checked("fn f(r: Result<int32,int32>) -> int32 { return match(r) { Result.Ok(x) => x }; }").unwrap_err();
    assert!(
        issues.iter().any(|d| d.code.as_deref() == Some("E_MATCH_MISSING")
            && d.message.contains("Result.Error(_)")),
        "{issues:?}"
    );
    checked("enum EnumResult { Ok = 0, Error = 1 } fn f(v: EnumResult) -> int32 { return match(v) { EnumResult.Ok => 1, EnumResult.Error => 0 }; }").unwrap();
    checked("enum EnumResult { Ok = 0, Err = 1 } fn f(v: EnumResult) -> int32 { return match(v) { EnumResult.Ok => 1, EnumResult.Err => 0 }; }").unwrap();
}
