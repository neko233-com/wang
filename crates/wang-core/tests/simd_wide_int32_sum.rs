use std::{path::PathBuf, sync::Arc};

use wang_core::{
    ast::Stmt,
    checker::Res,
    driver::{build_script, build_sources},
    ir::{Call, CallTarget, SimdEffect, SimdOp},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    types::{IntTy, Type},
    CheckedProject, Diagnostic,
};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn wide_sum_has_one_checked_vector_operand_and_signed_i64_result() {
    let project = check(r#"
        fn source(v: int32x4) -> int32x4 { return v; }
        fn total(v: int32x4) -> int64 { return Simd.SumWideInt32(source(v)); }
    "#).unwrap();
    let body = project.functions["m0::total"].body.as_ref().unwrap();
    let [Stmt::Return { value: Some(expr), .. }] = body.stmts.as_slice() else {
        panic!("expected one checked return");
    };
    let res = &project.resolutions[expr.id as usize];
    let op = SimdOp::SumWideInt32;
    assert!(matches!(res, Res::Simd { op: actual } if *actual == op));
    let call = Call::lower(expr, res).unwrap();
    assert!(matches!(call.target, CallTarget::Simd(actual) if actual == op));
    assert_eq!(op.name(), "Simd.SumWideInt32");
    assert_eq!(op.opcode(), "simd.sum_wide_i32");
    assert_eq!(op.signature(), (&[Type::Int32x4][..], Type::Int(IntTy::I64)));
    assert_eq!(op.effect(), SimdEffect::Value);
    assert!(op.memory().is_none());
    assert_eq!(project.types[expr.id as usize], Type::Int(IntTy::I64));
    let [operand] = call.arguments() else { panic!("one eager source operand"); };
    assert_eq!(project.types[operand.id as usize], Type::Int32x4);
    assert!(matches!(project.resolutions[operand.id as usize], Res::Fn { .. }));
    assert_eq!(call.operands().map(|value| value.id).collect::<Vec<_>>(), [operand.id]);
}

#[test]
fn wide_sum_refuses_wrong_type_arity_and_nonordinary_context_statically() {
    for (source, code, text) in [
        ("fn f(v: int32x4) { Simd.SumWideInt32(v, v); }", None, "expects 1 argument"),
        ("fn f(v: float32x4) { Simd.SumWideInt32(v); }", Some("E_SIMD_WIDE_SUM_TYPE"), "int32x4 operand, found float32x4"),
        ("fn f(v: int64) { Simd.SumWideInt32(v); }", Some("E_SIMD_WIDE_SUM_TYPE"), "int32x4 operand, found int64"),
        ("fn f(v: any) { Simd.SumWideInt32(v); }", Some("E_SIMD_WIDE_SUM_TYPE"), "int32x4 operand, found any"),
        ("fn f<T>(v: T) { Simd.SumWideInt32(v); }", Some("E_SIMD_WIDE_SUM_TYPE"), "requires a concrete int32x4 operand"),
        ("async fn f() { Simd.SumWideInt32(Simd.Int32x4(0, 0, 0, 0)); }", Some("E_SIMD_WIDE_SUM_SCOPE"), "ordinary synchronous"),
        ("@NoAlloc fn f(v: int32x4) -> int64 { return Simd.SumWideInt32(v); } fn main() {}", Some("E_EFFECT_UNPROVEN"), "unverified builtin"),
    ] {
        let errors = check(source).expect_err("statically refused, never executed");
        assert!(errors.iter().any(|d| {
            code.is_none_or(|expected| d.code.as_deref() == Some(expected)) && d.message.contains(text)
        }), "{source}\n{errors:?}");
    }
}

#[test]
fn wide_sum_uses_existing_simd_module_authority() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("signed-tile-total-policy", "main.wang");
    manifest.modules.allow = vec!["Simd".into()];
    manifest.modules.deny = vec!["Simd".into()];
    let project = Project {
        root: root.clone(), entry: root.join("main.wang"), manifest, single_file: true,
    };
    let source = "fn f(v: int32x4) -> int64 { return Simd.SumWideInt32(v); } fn main() {}";
    let errors = build_script(&project, None, source.into(), ScriptInput::None)
        .err().expect("module denial still applies");
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{errors:?}");
}
