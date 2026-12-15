use std::{path::PathBuf, sync::Arc};

use wang_core::{
    ast::Stmt,
    checker::Res,
    driver::{build_script, build_sources},
    ir::{Call, CallTarget, SimdEffect, SimdElement, SimdOp},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    types::{IntTy, Type},
    CheckedProject, Diagnostic,
};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn signed_prefix_operands_and_raw_element_are_exact() {
    let project = checked(r#"
fn get(b: bytes, i: int32, n: int32) -> int32x4 { return Simd.LoadInt32Tail(b, i, n); }
fn none(b: bytes) -> int32x4 { return Simd.LoadInt32Tail(b, 0, 0); }
fn put(b: bytes, i: int32, n: int32, v: int32x4) { Simd.StoreInt32Tail(b, i, n, v); }
"#).unwrap();
    for (name, expected, writes) in [
        ("get", SimdOp::LoadInt32Tail, false),
        ("none", SimdOp::LoadInt32Tail, false),
        ("put", SimdOp::StoreInt32Tail, true),
    ] {
        let body = project.functions[&format!("m0::{name}")].body.as_ref().unwrap();
        let [statement] = body.stmts.as_slice() else { panic!("one checked prefix call"); };
        let expr = match statement {
            Stmt::Return { value: Some(expr), .. } | Stmt::Expr(expr) => expr,
            _ => panic!("unexpected prefix call"),
        };
        let res = &project.resolutions[expr.id as usize];
        assert!(matches!(res, Res::Simd { op } if *op == expected));
        let call = Call::lower(expr, res).unwrap();
        assert!(matches!(call.target, CallTarget::Simd(op) if op == expected));
        assert!(expected.is_tail() && !expected.is_float32_tail());
        let (params, ret) = expected.signature();
        assert_eq!(params[..3], [Type::Bytes, Type::Int(IntTy::I32), Type::Int(IntTy::I32)]);
        assert_eq!(ret, if writes { Type::Void } else { Type::Int32x4 });
        if writes { assert_eq!(params[3], Type::Int32x4); }
        assert_eq!(project.types[expr.id as usize], ret);
        let operands: Vec<_> = call.operands().map(|arg| arg.id).collect();
        assert_eq!(operands, call.arguments().iter().map(|arg| arg.id).collect::<Vec<_>>());
        assert_eq!(
            operands.iter().map(|&id| &project.types[id as usize]).collect::<Vec<_>>(),
            params.iter().collect::<Vec<_>>(),
        );
        let memory = expected.memory().unwrap();
        assert_eq!(memory.element, SimdElement::Int32);
        assert_eq!(memory.writes, writes);
        assert_eq!(expected.effect(), if writes { SimdEffect::WriteBytes } else { SimdEffect::ReadBytes });
    }
    for full in [SimdOp::Load, SimdOp::Store, SimdOp::LoadFloat32, SimdOp::StoreFloat32] {
        assert!(!full.is_tail());
    }
    assert!(SimdOp::LoadFloat32Tail.is_tail() && SimdOp::LoadFloat32Tail.is_float32_tail());
    assert_eq!(SimdOp::FLOAT32_TAIL_MAX, SimdOp::TAIL_MAX);
}

#[test]
fn signed_prefix_rejects_wrong_types_counts_and_nonordinary_calls_statically() {
    for (source, code) in [
        ("fn f(b: bytes) { Simd.LoadInt32Tail(b, 0, 5); }", "E_SIMD_TAIL_COUNT"),
        ("fn f(b: bytes) { Simd.LoadInt32Tail(b, 0, -1); }", "E_SIMD_TAIL_COUNT"),
        ("fn f(b: bytes, i: int64) { Simd.LoadInt32Tail(b, i, 4); }", "E_SIMD_TAIL_TYPE"),
        ("fn f(b: bytes, n: uint32) { Simd.LoadInt32Tail(b, 0, n); }", "E_SIMD_TAIL_TYPE"),
        ("fn f(b: any) { Simd.LoadInt32Tail(b, 0, 1); }", "E_SIMD_TAIL_TYPE"),
        ("fn f<T>(b: T) { Simd.LoadInt32Tail(b, 0, 0); }", "E_SIMD_TAIL_TYPE"),
        ("fn f(b: bytes, v: float32x4) { Simd.StoreInt32Tail(b, 0, 2, v); }", "E_SIMD_TAIL_TYPE"),
        ("async fn f(b: bytes) { Simd.LoadInt32Tail(b, 0, 0); }", "E_SIMD_TAIL_SCOPE"),
    ] {
        let errors = checked(source).expect_err("reject during checking without running");
        assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)), "{source}\n{errors:?}");
    }
    let errors = checked("fn f(b: bytes) { Simd.LoadInt32Tail(b, 0); }")
        .expect_err("count is required");
    assert!(errors.iter().any(|d| d.message.contains("expects 3 argument")), "{errors:?}");
}

#[test]
fn signed_prefix_retains_capability_and_existing_effect_boundary() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("signed-prefix-policy", "main.wang");
    manifest.modules.allow = vec!["Simd".into()];
    manifest.modules.deny = vec!["Simd".into()];
    let project = Project {
        root: root.clone(), entry: root.join("main.wang"), manifest, single_file: true,
    };
    let source = "fn get(b: bytes) -> int32x4 { return Simd.LoadInt32Tail(b, 0, 0); } fn main() {}";
    let errors = build_script(&project, None, source.into(), ScriptInput::None)
        .err().expect("Simd remains denied");
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{errors:?}");

    let errors = checked(&format!("@NoAlloc {source}")).expect_err("no new verified byte[] admission");
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_EFFECT_UNPROVEN")
        && d.message.contains("byte[]")), "{errors:?}");
}
