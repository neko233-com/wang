use std::{path::PathBuf, sync::Arc};
use wang_core::{
    ast::{Expr, Stmt},
    checker::Res,
    driver::{build_script, build_sources},
    ir::{Call, CallTarget, SimdEffect, SimdElement, SimdOp},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    types::{IntTy, Type},
    CheckedProject, Diagnostic,
};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn call<'a>(p: &'a CheckedProject, expr: &'a Expr) -> Call<'a> {
    let res = &p.resolutions[expr.id as usize];
    assert!(matches!(res, Res::Simd { op } if op.is_float32_tail()));
    Call::lower(expr, res).expect("checked tail call")
}

#[test]
fn prefix_operands_remain_typed_eager_and_distinct_from_full_windows() {
    let p = check(r#"
        fn get(b: bytes, i: int32, n: int32) -> float32x4 {
            return Simd.LoadFloat32Tail(b, i, n);
        }
        fn get_empty(b: bytes) -> float32x4 { return Simd.LoadFloat32Tail(b, 0, 0); }
        fn put(b: bytes, i: int32, n: int32, v: float32x4) {
            Simd.StoreFloat32Tail(b, i, n, v);
        }
    "#).unwrap();
    for (key, expected) in [
        ("get", SimdOp::LoadFloat32Tail),
        ("get_empty", SimdOp::LoadFloat32Tail),
        ("put", SimdOp::StoreFloat32Tail),
    ] {
        let body = p.functions[&format!("m0::{key}")].body.as_ref().unwrap();
        let [statement] = body.stmts.as_slice() else { panic!("expected exact body") };
        let expr = match statement {
            Stmt::Return { value: Some(expr), .. } | Stmt::Expr(expr) => expr,
            _ => panic!("expected checked prefix call"),
        };
        let c = call(&p, expr);
        assert!(matches!(c.target, CallTarget::Simd(op) if op == expected));
        let (params, ret) = expected.signature();
        assert_eq!(params[..3], [Type::Bytes, Type::Int(IntTy::I32), Type::Int(IntTy::I32)]);
        assert_eq!(p.types[expr.id as usize], ret);
        assert_eq!(c.arguments().len(), params.len());
        let ids: Vec<_> = c.operands().map(|arg| arg.id).collect();
        assert_eq!(ids, c.arguments().iter().map(|arg| arg.id).collect::<Vec<_>>());
        assert_eq!(ids.iter().map(|&id| &p.types[id as usize]).collect::<Vec<_>>(),
            params.iter().collect::<Vec<_>>());
        let mem = expected.memory().unwrap();
        assert_eq!(mem.element, SimdElement::Float32);
        assert_eq!(mem.writes, expected == SimdOp::StoreFloat32Tail);
        assert_eq!(expected.effect(), if mem.writes { SimdEffect::WriteBytes } else { SimdEffect::ReadBytes });
    }
    assert!(!SimdOp::LoadFloat32.is_float32_tail());
    assert!(!SimdOp::StoreFloat32.is_float32_tail());
}

#[test]
fn malformed_tail_sources_are_rejected_without_execution() {
    for (source, code, message) in [
        ("fn f(b: bytes) { Simd.LoadFloat32Tail(b, 0); }", None, "expects 3 argument"),
        ("fn f(b: bytes) { Simd.LoadFloat32Tail(b, 0, 5); }", Some("E_SIMD_TAIL_COUNT"), "requires a lane count in 0..=4"),
        ("fn f(b: bytes) { Simd.LoadFloat32Tail(b, 0, -1); }", Some("E_SIMD_TAIL_COUNT"), "requires a lane count in 0..=4"),
        ("fn f(b: bytes, i: int64, n: int32) { Simd.LoadFloat32Tail(b, i, n); }", Some("E_SIMD_TAIL_TYPE"), "int32 operand, found int64"),
        ("fn f(b: bytes, n: uint32) { Simd.LoadFloat32Tail(b, 0, n); }", Some("E_SIMD_TAIL_TYPE"), "int32 operand, found uint32"),
        ("fn f(b: any) { Simd.LoadFloat32Tail(b, 0, 4); }", Some("E_SIMD_TAIL_TYPE"), "byte[] operand, found any"),
        ("fn f<T>(b: T) { Simd.LoadFloat32Tail(b, 0, 4); }", Some("E_SIMD_TAIL_TYPE"), "requires a concrete byte[] operand"),
        ("fn f(b: bytes, v: int32x4) { Simd.StoreFloat32Tail(b, 0, 4, v); }", Some("E_SIMD_TAIL_TYPE"), "float32x4 operand, found int32x4"),
        ("async fn f(b: bytes) { Simd.LoadFloat32Tail(b, 0, 0); }", Some("E_SIMD_TAIL_SCOPE"), "ordinary synchronous"),
    ] {
        let errors = check(source).expect_err("malformed source must remain a check-only failure");
        assert!(
            errors.iter().any(|d| {
                code.is_none_or(|code| d.code.as_deref() == Some(code)) && d.message.contains(message)
            }),
            "{source}\n{errors:?}"
        );
    }
}

#[test]
fn prefix_calls_keep_simd_policy_and_reject_effect_expansion() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("tail-policy", "main.wang");
    manifest.modules.allow = vec!["Simd".into()];
    manifest.modules.deny = vec!["Simd".into()];
    let project = Project {
        root: root.clone(), entry: root.join("main.wang"), manifest, single_file: true,
    };
    let source = "fn get(b: bytes) -> float32x4 { return Simd.LoadFloat32Tail(b, 0, 0); } fn main() {}";
    let refused = build_script(&project, None, source.into(), ScriptInput::None)
        .err().expect("checked namespace remains denied");
    assert!(refused.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{refused:?}");

    // NoAlloc rejects the byte[] formal before analyzing the operation body.
    let unproved = check(r#"
        @NoAlloc fn get(b: bytes) -> float32x4 { return Simd.LoadFloat32Tail(b, 0, 0); }
        fn main() {}
    "#).expect_err("byte[] does not expand the existing NoAlloc type catalogue");
    assert!(
        unproved.iter().any(|d| {
            d.code.as_deref() == Some("E_EFFECT_UNPROVEN")
                && d.message.contains("@NoAlloc:")
                && d.message.contains("type ")
                && d.message.contains("byte[]")
                && d.message.contains("is outside the verified subset")
        }),
        "{unproved:?}"
    );
}
