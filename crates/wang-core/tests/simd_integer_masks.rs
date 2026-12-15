use std::{path::PathBuf, sync::Arc};
use wang_core::{
    ast::{ExprKind, Stmt},
    checker::Res,
    driver::{build_script, build_sources},
    ir::{Call, CallTarget, SimdOp},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    types::{Type, UIntTy},
    CheckedProject, Diagnostic,
};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn integer_mask_calls_have_exact_ordinary_signatures_and_eager_operands() {
    let p = checked(r#"
fn less(a: int32x4, b: int32x4) -> int32x4 { return Simd.LessInt32(a, b); }
fn select(mask: int32x4, yes: int32x4, no: int32x4) -> int32x4 {
    return Simd.SelectInt32(mask, yes, no);
}
fn mask(a: int32x4) -> uint32 { return Simd.MaskBits(a); }
"#).unwrap();
    for (name, op, arity, ret) in [
        ("less", SimdOp::LessInt32, 2, Type::Int32x4),
        ("select", SimdOp::SelectInt32, 3, Type::Int32x4),
        ("mask", SimdOp::MaskBits, 1, Type::UInt(UIntTy::U32)),
    ] {
        let body = p.functions[&format!("m0::{name}")].body.as_ref().unwrap();
        let [Stmt::Return { value: Some(expr), .. }] = body.stmts.as_slice() else {
            panic!("expected direct checked call");
        };
        let ExprKind::Call { args, .. } = &expr.kind else { panic!("expected call") };
        let res = &p.resolutions[expr.id as usize];
        assert!(matches!(res, Res::Simd { op: resolved } if *resolved == op));
        let call = Call::lower(expr, res).unwrap();
        assert!(matches!(call.target, CallTarget::Simd(resolved) if resolved == op));
        assert_eq!(op.signature().1, ret);
        assert_eq!(p.types[expr.id as usize], ret);
        assert_eq!(args.len(), arity);
        assert_eq!(call.operands().map(|a| a.id).collect::<Vec<_>>(),
            args.iter().map(|a| a.id).collect::<Vec<_>>());
        assert!(args.iter().all(|a| p.types[a.id as usize] == Type::Int32x4));
    }
}

#[test]
fn type_scope_and_arity_are_checked_without_running_rejected_bodies() {
    for (src, check) in [
        ("fn f(a: int32x4, b: float32x4) { Simd.LessInt32(a, b); }", "concrete int32x4"),
        ("fn f(a: int32x4, b: int32) { Simd.SelectInt32(a, b, a); }", "concrete int32x4"),
        ("fn f(a: any) { Simd.MaskBits(a); }", "concrete int32x4"),
        ("fn f(a: int32x4) { Simd.LessInt32(a); }", "expects 2 argument"),
        ("async fn f() { Simd.MaskBits(Simd.Int32x4(0, 0, 0, 0)); }", "ordinary synchronous"),
        ("fn f<T>(a: T) { Simd.MaskBits(a); }", "concrete int32x4"),
        ("@NoAlloc fn f(a: int32x4) -> uint32 { return Simd.MaskBits(a); } fn main() {}", "unverified builtin"),
    ] {
        let errors = checked(src).expect_err("must refuse statically");
        assert!(errors.iter().any(|d| d.message.contains(check)), "{src}\n{errors:?}");
    }
}

#[test]
fn pipeline_keeps_the_existing_simd_capability_and_shadowing() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("mask-policy", "main.wang");
    manifest.modules.allow = vec!["Simd".into()];
    manifest.modules.deny = vec!["Simd".into()];
    let p = Project {
        root: root.clone(), entry: root.join("main.wang"), manifest, single_file: true,
    };
    let intrinsic = "fn mask(a: int32x4) -> uint32 { return Simd.MaskBits(a); } fn main() {}";
    let errors = build_script(&p, None, intrinsic.into(), ScriptInput::None)
        .err().expect("the checked namespace remains denied");
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{errors:?}");

    let ordinary = r#"
class LocalSimd {
    seed: int32;
    fn MaskBits(n: int32) -> int32 { return self.seed + n; }
}
fn shadow(Simd: LocalSimd, n: int32) -> int32 { return Simd.MaskBits(n); }
fn main() {}
"#;
    let (build, _) = build_script(&p, None, ordinary.into(), ScriptInput::None).unwrap();
    assert!(build.program.resolutions.iter().any(|r| matches!(r, Res::UserMethod { .. })));
    assert!(!build.program.resolutions.iter().any(|r| {
        matches!(r, Res::Simd { op } if op.integer_mask_pipeline())
    }));
}
