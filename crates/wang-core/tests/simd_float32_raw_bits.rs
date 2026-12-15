use std::{path::PathBuf, sync::Arc};
use wang_core::{
    ast::Stmt,
    checker::Res,
    driver::{build_script, build_sources},
    ir::{Call, CallTarget, SimdEffect, SimdOp},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    types::Type,
    CheckedProject, Diagnostic,
};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn raw_bit_transport_lowers_one_exact_eager_vector_operand_each_way() {
    let p = check(r#"
        fn wordseed(v: int32x4) -> int32x4 { return v; }
        fn floatseed(v: float32x4) -> float32x4 { return v; }
        fn from_bits(v: int32x4) -> float32x4 {
            return Simd.Float32x4FromRawBits(wordseed(v));
        }
        fn to_bits(v: float32x4) -> int32x4 {
            return Simd.Float32x4ToRawBits(floatseed(v));
        }
    "#).unwrap();
    for (key, op, source, output) in [
        ("from_bits", SimdOp::Float32x4FromRawBits, Type::Int32x4, Type::Float32x4),
        ("to_bits", SimdOp::Float32x4ToRawBits, Type::Float32x4, Type::Int32x4),
    ] {
        let f = p.functions[&format!("m0::{key}")].body.as_ref().unwrap();
        let [Stmt::Return { value: Some(expr), .. }] = f.stmts.as_slice() else {
            panic!("expected exact typed return");
        };
        let res = &p.resolutions[expr.id as usize];
        assert!(matches!(res, Res::Simd { op: resolved } if *resolved == op));
        let call = Call::lower(expr, res).unwrap();
        assert!(matches!(call.target, CallTarget::Simd(target) if target == op));
        assert_eq!(op.signature().0, std::slice::from_ref(&source));
        assert_eq!(op.signature().1, output);
        assert_eq!(op.effect(), SimdEffect::Value);
        assert!(op.memory().is_none());
        assert_eq!(p.types[expr.id as usize], output);
        let [arg] = call.arguments() else { panic!("one checked operand required") };
        assert_eq!(p.types[arg.id as usize], source);
        assert!(matches!(p.resolutions[arg.id as usize], Res::Fn { .. }));
        assert_eq!(call.operands().map(|v| v.id).collect::<Vec<_>>(), [arg.id]);
    }
}

#[test]
fn bit_transport_is_not_a_general_cast_or_erased_recovery() {
    for (source, code, expected) in [
        ("fn f(v: float32x4) { Simd.Float32x4ToRawBits(v, v); }", None, "expects 1 argument"),
        ("fn f(v: float32x4) { Simd.Float32x4FromRawBits(v); }", Some("E_SIMD_RAW_BITS_TYPE"), "int32x4 operand, found float32x4"),
        ("fn f(v: any) { Simd.Float32x4ToRawBits(v); }", Some("E_SIMD_RAW_BITS_TYPE"), "float32x4 operand, found any"),
        ("fn f<T>(v: T) { Simd.Float32x4FromRawBits(v); }", Some("E_SIMD_RAW_BITS_TYPE"), "requires a concrete int32x4 operand"),
        ("fn f(v: float32x4) -> int32x4 { return v as int32x4; }", None, "cannot cast"),
        ("fn f(v: int32x4) -> float32x4 { return v as float32x4; }", None, "cannot cast"),
        ("async fn f() { Simd.Float32x4FromRawBits(Simd.Int32x4(0, 0, 0, 0)); }", Some("E_SIMD_RAW_BITS_SCOPE"), "ordinary synchronous"),
        ("@NoAlloc fn f(v: float32x4) -> int32x4 { return Simd.Float32x4ToRawBits(v); } fn main() {}", Some("E_EFFECT_UNPROVEN"), "unverified builtin"),
    ] {
        let errors = check(source).expect_err("statically refused, never executed");
        assert!(
            errors.iter().any(|d| {
                code.is_none_or(|code| d.code.as_deref() == Some(code)) && d.message.contains(expected)
            }),
            "{source}\n{errors:?}"
        );
    }
}

#[test]
fn raw_bit_transport_uses_existing_simd_module_authority() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("raw-lane-policy", "main.wang");
    manifest.modules.allow = vec!["Simd".into()];
    manifest.modules.deny = vec!["Simd".into()];
    let project = Project {
        root: root.clone(), entry: root.join("main.wang"), manifest, single_file: true,
    };
    for source in [
        "fn go(a: float32x4) -> int32x4 { return Simd.Float32x4ToRawBits(a); } fn main() {}",
        "fn go(a: int32x4) -> float32x4 { return Simd.Float32x4FromRawBits(a); } fn main() {}",
    ] {
        let errors = build_script(&project, None, source.into(), ScriptInput::None)
            .err().expect("module denial still applies");
        assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{errors:?}");
    }
}
