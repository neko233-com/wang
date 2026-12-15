use std::{path::PathBuf, sync::Arc};

use wang_core::{
    ast::{ExprKind, Stmt},
    checker::Res,
    driver::{build_script, build_sources},
    ir::{Call, CallTarget, SimdOp},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    types::Type,
    CheckedProject, Diagnostic,
};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn signed_extrema_keep_the_exact_ordered_by_value_operands() {
    let project = checked(r#"
fn lower(a: int32x4, b: int32x4) -> int32x4 { return Simd.MinInt32(a, b); }
fn upper(a: int32x4, b: int32x4) -> int32x4 { return Simd.MaxInt32(a, b); }
fn limit(a: int32x4, lo: int32x4, hi: int32x4) -> int32x4 { return Simd.ClampInt32(a, lo, hi); }
"#).unwrap();
    for (name, op, inputs) in [
        ("lower", SimdOp::MinInt32, 2),
        ("upper", SimdOp::MaxInt32, 2),
        ("limit", SimdOp::ClampInt32, 3),
    ] {
        let body = project.functions[&format!("m0::{name}")].body.as_ref().unwrap();
        let [Stmt::Return { value: Some(expr), .. }] = body.stmts.as_slice() else {
            panic!("expected a direct return");
        };
        let ExprKind::Call { args, .. } = &expr.kind else { panic!("expected a checked call"); };
        let res = &project.resolutions[expr.id as usize];
        assert!(matches!(res, Res::Simd { op: found } if *found == op));
        assert!(op.integer_mask_pipeline() && !op.int32_word_op() && op.memory().is_none());
        let expected = vec![Type::Int32x4; inputs];
        assert_eq!(op.signature().0, expected.as_slice());
        assert_eq!(op.signature().1, Type::Int32x4);
        assert_eq!(project.types[expr.id as usize], Type::Int32x4);
        let call = Call::lower(expr, res).unwrap();
        assert!(matches!(call.target, CallTarget::Simd(found) if found == op));
        assert_eq!(args.len(), inputs);
        assert!(args.iter().all(|arg| project.types[arg.id as usize] == Type::Int32x4));
        assert_eq!(
            call.operands().map(|arg| arg.id).collect::<Vec<_>>(),
            args.iter().map(|arg| arg.id).collect::<Vec<_>>(),
        );
    }
}

#[test]
fn extrema_do_not_erase_type_scope_or_effect_requirements() {
    for (source, diagnostic) in [
        ("fn f(a: int32x4, b: float32x4) { Simd.MinInt32(a, b); }", "E_SIMD_MASK_TYPE"),
        ("fn f(a: any, b: int32x4) { Simd.MaxInt32(a, b); }", "E_SIMD_MASK_TYPE"),
        ("fn f<T>(a: int32x4, hi: T) { Simd.ClampInt32(a, a, hi); }", "E_SIMD_MASK_TYPE"),
        ("async fn f(a: int32x4) { Simd.ClampInt32(a, a, a); }", "E_SIMD_MASK_SCOPE"),
    ] {
        let errors = checked(source).expect_err("must refuse during checking");
        assert!(errors.iter().any(|d| d.code.as_deref() == Some(diagnostic)), "{source}\n{errors:?}");
    }
    let errors = checked("fn f(a: int32x4) { Simd.ClampInt32(a, a); }")
        .expect_err("third bound is required");
    assert!(errors.iter().any(|d| d.message.contains("expects 3 argument")), "{errors:?}");

    let errors = checked("@NoAlloc fn f(a: int32x4) -> int32x4 { return Simd.MinInt32(a, a); } fn main() {}")
        .expect_err("by-value lowering is not a new verified-effect admission");
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_EFFECT_UNPROVEN")
        && d.message.contains("Simd.MinInt32")), "{errors:?}");
}

#[test]
fn extrema_follow_existing_simd_policy_and_do_not_capture_user_methods() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("extrema-policy", "main.wang");
    manifest.modules.allow = vec!["Simd".into()];
    manifest.modules.deny = vec!["Simd".into()];
    let project = Project {
        root: root.clone(),
        entry: root.join("main.wang"),
        manifest,
        single_file: true,
    };
    for expression in ["Simd.MinInt32(a, a)", "Simd.MaxInt32(a, a)", "Simd.ClampInt32(a, a, a)"] {
        let source = format!("fn f(a: int32x4) -> int32x4 {{ return {expression}; }} fn main() {{}}");
        let errors = build_script(&project, None, source, ScriptInput::None)
            .err().expect("Simd remains denied");
        assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{errors:?}");
    }
    let source = r#"
class Limits {
    offset: int32;
    fn ClampInt32(value: int32) -> int32 { return self.offset + value; }
}
fn f(Simd: Limits, x: int32) -> int32 { return Simd.ClampInt32(x); }
fn main() {}
"#;
    let (build, _) = build_script(&project, None, source.into(), ScriptInput::None).unwrap();
    assert!(build.program.resolutions.iter().any(|r| matches!(r, Res::UserMethod { .. })));
    assert!(!build.program.resolutions.iter().any(|r| matches!(r, Res::Simd { .. })));
}
