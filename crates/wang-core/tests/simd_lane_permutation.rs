use std::{fmt::Write, path::PathBuf, sync::Arc};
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
fn permute_lowers_one_eager_vector_and_four_typed_immediates() {
    let p = check(r#"
        fn seed_i(a: int32x4) -> int32x4 { return a; }
        fn seed_f(a: float32x4) -> float32x4 { return a; }
        fn perm_i(v: int32x4) -> int32x4 { return Simd.PermuteInt32(seed_i(v), 2, 0, 3, 1); }
        fn perm_f(v: float32x4) -> float32x4 { return Simd.PermuteFloat32(seed_f(v), 1, 3, 0, 1); }
    "#).unwrap();
    for (name, carrier, selectors, bytes) in [
        ("perm_i", Type::Int32x4, [2, 0, 3, 1], [8,9,10,11, 0,1,2,3, 12,13,14,15, 4,5,6,7]),
        ("perm_f", Type::Float32x4, [1, 3, 0, 1], [4,5,6,7, 12,13,14,15, 0,1,2,3, 4,5,6,7]),
    ] {
        let f = p.functions[&format!("m0::{name}")].body.as_ref().unwrap();
        let [Stmt::Return { value: Some(expr), .. }] = f.stmts.as_slice() else {
            panic!("one checked return");
        };
        let res = &p.resolutions[expr.id as usize];
        let Res::Simd { op } = res else { panic!("a checked permutation") };
        assert!(matches!((name, op), ("perm_i", SimdOp::PermuteInt32(_)) | ("perm_f", SimdOp::PermuteFloat32(_))));
        let immediate = op.lane_permutation().unwrap();
        assert_eq!(immediate.lanes(), selectors);
        assert_eq!(immediate.little_endian_shuffle(), bytes);
        assert_eq!(op.effect(), SimdEffect::Value);
        assert!(op.memory().is_none());
        let c = Call::lower(expr, res).unwrap();
        assert!(matches!(c.target, CallTarget::Simd(resolved) if resolved == *op));
        assert_eq!(p.types[expr.id as usize], carrier);
        let [value, a, b, cnd, d] = c.arguments() else { panic!("value and four checked literals") };
        assert_eq!(p.types[value.id as usize], carrier);
        assert!(matches!(p.resolutions[value.id as usize], Res::Fn { .. }));
        for i in [a, b, cnd, d] {
            assert_eq!(p.types[i.id as usize], Type::Int(IntTy::I32));
        }
        assert_eq!(c.operands().map(|v| v.id).collect::<Vec<_>>(), [value.id]);
    }
}

#[test]
fn every_literal_selector_tuple_is_four_complete_input_words() {
    let mut source = String::from("fn f(v: int32x4) {\n");
    for a in 0u8..4 {
        for b in 0u8..4 {
            for c in 0u8..4 {
                for d in 0u8..4 {
                    writeln!(source, "Simd.PermuteInt32(v, {a}, {b}, {c}, {d});").unwrap();
                }
            }
        }
    }
    source.push_str("}\n");
    let p = check(&source).unwrap();
    let body = p.functions["m0::f"].body.as_ref().unwrap();
    assert_eq!(body.stmts.len(), 256);
    for (n, stmt) in body.stmts.iter().enumerate() {
        let Stmt::Expr(expr) = stmt else { panic!("expected direct checked call") };
        let Res::Simd { op: SimdOp::PermuteInt32(imm) } = p.resolutions[expr.id as usize] else {
            panic!("missing typed immediate")
        };
        let source_lane = [(n / 64) as u8, (n / 16 % 4) as u8, (n / 4 % 4) as u8, (n % 4) as u8];
        assert_eq!(imm.lanes(), source_lane);
        for (dst, group) in imm.little_endian_shuffle().chunks_exact(4).enumerate() {
            let first = 4 * source_lane[dst];
            assert_eq!(group, [first, first + 1, first + 2, first + 3]);
        }
    }
}

#[test]
fn permute_never_admits_runtime_selectors_erased_vectors_or_unproved_roles() {
    for (source, code, expected) in [
        ("fn f(v: int32x4) { Simd.PermuteInt32(v, 0, 1, 2); }", None, "expects 5 argument"),
        ("fn f(v: int32x4, i: int32) { Simd.PermuteInt32(v, 0, i, 2, 3); }", Some("E_SIMD_LANE"), "integer literal"),
        ("fn f(v: float32x4) { Simd.PermuteFloat32(v, 0, 1, 2, 4); }", Some("E_SIMD_LANE"), "integer literal"),
        ("fn f(v: float32x4) { Simd.PermuteFloat32(v, 0, -1, 2, 3); }", Some("E_SIMD_LANE"), "integer literal"),
        ("fn f(v: any) { Simd.PermuteInt32(v, 3, 1, 0, 0); }", Some("E_SIMD_PERMUTE_TYPE"), "int32x4 operand, found any"),
        ("fn f(v: int32x4) { Simd.PermuteFloat32(v, 3, 1, 0, 0); }", Some("E_SIMD_PERMUTE_TYPE"), "float32x4 operand, found int32x4"),
        ("async fn f() { Simd.PermuteInt32(Simd.Int32x4(0, 0, 0, 0), 1, 2, 3, 0); }", Some("E_SIMD_PERMUTE_SCOPE"), "ordinary synchronous"),
        ("@NoAlloc fn f(v: float32x4) -> float32x4 { return Simd.PermuteFloat32(v, 1, 3, 0, 0); } fn main() {}", Some("E_EFFECT_UNPROVEN"), "unverified builtin"),
    ] {
        let errors = check(source).expect_err("check only, never execute");
        assert!(
            errors.iter().any(|d| {
                code.is_none_or(|code| d.code.as_deref() == Some(code)) && d.message.contains(expected)
            }),
            "{source}\n{errors:?}"
        );
    }

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("permute-policy", "main.wang");
    manifest.modules.allow = vec!["Simd".into()];
    manifest.modules.deny = vec!["Simd".into()];
    let project = Project {
        root: root.clone(), entry: root.join("main.wang"), manifest, single_file: true,
    };
    let source = "fn shuffle(v: float32x4) -> float32x4 { return Simd.PermuteFloat32(v, 0, 0, 2, 3); } fn main() {}";
    let errors = build_script(&project, None, source.into(), ScriptInput::None)
        .err().expect("existing capability remains required");
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{errors:?}");
}
