use std::{path::PathBuf, sync::Arc};
use wang_core::{
    ast::Stmt,
    checker::Res,
    driver::{build_script, build_sources},
    ir::{canonical_f32_bits, Call, CallTarget, SimdEffect, SimdOp},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    types::Type,
    CheckedProject, Diagnostic,
};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn binary32_result_word_policy_does_not_touch_non_nan_words() {
    for (word, expected) in [
        (0xff81_2345, 0x7fc0_0000), (0x7f81_2345, 0x7fc0_0000),
        (0xffc2_3456, 0x7fc0_0000), (0x7fe5_4321, 0x7fc0_0000),
        (0x7f80_0001, 0x7fc0_0000), (0xffff_ffff, 0x7fc0_0000),
        (0x7fc0_0000, 0x7fc0_0000), (0x7f80_0000, 0x7f80_0000),
        (0xff80_0000, 0xff80_0000), (0x7f7f_ffff, 0x7f7f_ffff),
        (0xff7f_ffff, 0xff7f_ffff), (0x8000_0000, 0x8000_0000),
        (0, 0), (1, 1), (0x8000_0001, 0x8000_0001),
    ] {
        assert_eq!(canonical_f32_bits(word), expected, "{word:#010x}");
    }
}

#[test]
fn checked_opt_in_has_exact_eager_by_value_operands() {
    let p = check(r#"
        fn pass(v: float32x4) -> float32x4 { return v; }
        fn add(a: float32x4, b: float32x4) -> float32x4 {
            return Simd.AddFloat32Canonical(pass(a), pass(b));
        }
        fn mul(a: float32x4, b: float32x4) -> float32x4 {
            return Simd.MulFloat32Canonical(pass(a), pass(b));
        }
        fn sub(a: float32x4, b: float32x4) -> float32x4 {
            return Simd.SubFloat32Canonical(pass(a), pass(b));
        }
        fn div(a: float32x4, b: float32x4) -> float32x4 {
            return Simd.DivFloat32Canonical(pass(a), pass(b));
        }
        @NoAlloc fn plain(a: float32x4, b: float32x4) -> float32x4 {
            return Simd.AddFloat32(a, Simd.MulFloat32(a, b));
        }
        fn main() {}
    "#).unwrap();
    for (name, op) in [
        ("add", SimdOp::AddFloat32Canonical),
        ("sub", SimdOp::SubFloat32Canonical),
        ("mul", SimdOp::MulFloat32Canonical),
        ("div", SimdOp::DivFloat32Canonical),
    ] {
        let f = p.functions[&format!("m0::{name}")].body.as_ref().unwrap();
        let [Stmt::Return { value: Some(expr), .. }] = f.stmts.as_slice() else {
            panic!("expected one direct checked return");
        };
        let res = &p.resolutions[expr.id as usize];
        assert!(matches!(res, Res::Simd { op: resolved } if *resolved == op));
        let lowered = Call::lower(expr, res).unwrap();
        assert!(matches!(lowered.target, CallTarget::Simd(resolved) if resolved == op));
        assert_eq!(p.types[expr.id as usize], Type::Float32x4);
        assert_eq!(lowered.arguments().len(), 2);
        assert_eq!(
            lowered.operands().map(|arg| arg.id).collect::<Vec<_>>(),
            lowered.arguments().iter().map(|arg| arg.id).collect::<Vec<_>>()
        );
        assert!(lowered.operands().all(|arg| {
            p.types[arg.id as usize] == Type::Float32x4
                && matches!(p.resolutions[arg.id as usize], Res::Fn { .. })
        }));
        assert_eq!(op.effect(), SimdEffect::Value);
    }
    for op in [SimdOp::AddFloat32, SimdOp::MulFloat32] {
        assert!(!op.canonical_float32_arithmetic());
        assert!(p.resolutions.iter().any(|r| matches!(r, Res::Simd { op: found } if *found == op)));
    }
}

#[test]
fn exact_type_and_effect_authority_stay_checked() {
    for (source, code, text) in [
        ("fn f(a: float32x4) { Simd.AddFloat32Canonical(a); }", None, "expects 2 argument"),
        ("fn f(a: float32x4, b: int32x4) { Simd.MulFloat32Canonical(a, b); }", Some("E_SIMD_CANONICAL_TYPE"), "float32x4 operand, found int32x4"),
        ("fn f(a: any, b: float32x4) { Simd.AddFloat32Canonical(a, b); }", Some("E_SIMD_CANONICAL_TYPE"), "float32x4 operand, found any"),
        ("async fn f() { let a = Simd.Float32x4(1.0, 2.0, 3.0, 4.0); Simd.MulFloat32Canonical(a, a); }", Some("E_SIMD_CANONICAL_SCOPE"), "ordinary synchronous"),
        ("@NoAlloc fn f(a: float32x4, b: float32x4) -> float32x4 { return Simd.AddFloat32Canonical(a, b); } fn main() {}", Some("E_EFFECT_UNPROVEN"), "unverified builtin"),
        ("@Deterministic fn f(a: float32x4, b: float32x4) -> float32x4 { return Simd.MulFloat32Canonical(a, b); } fn main() {}", Some("E_EFFECT_UNPROVEN"), "outside the verified subset"),
        ("fn f(a: float32x4, b: int32x4) { Simd.SubFloat32Canonical(a, b); }", Some("E_SIMD_CANONICAL_TYPE"), "float32x4 operand, found int32x4"),
        ("async fn f() { let a = Simd.Float32x4(1.0, 2.0, 3.0, 4.0); Simd.DivFloat32Canonical(a, a); }", Some("E_SIMD_CANONICAL_SCOPE"), "ordinary synchronous"),
    ] {
        let errors = check(source).expect_err("statically refused, never executed");
        assert!(
            errors.iter().any(|d| code.is_none_or(|code| d.code.as_deref() == Some(code)) && d.message.contains(text)),
            "{source}\n{errors:?}"
        );
    }

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("canonical-policy", "main.wang");
    manifest.modules.allow = vec!["Simd".into()];
    manifest.modules.deny = vec!["Simd".into()];
    let project = Project {
        root: root.clone(), entry: root.join("main.wang"), manifest, single_file: true,
    };
    let source = "fn add(a: float32x4, b: float32x4) -> float32x4 { return Simd.AddFloat32Canonical(a, b); } fn main() {}";
    let errors = build_script(&project, None, source.into(), ScriptInput::None)
        .err().expect("Simd capability keeps its existing authority");
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{errors:?}");
}
