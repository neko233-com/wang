use std::{fmt::Write, path::PathBuf, sync::Arc};
use wang_core::{
    ast::Stmt,
    checker::Res,
    driver::{build_script, build_sources},
    ir::{Call, CallTarget, SimdEffect, SimdOp, SimdWordShiftKind},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    types::{IntTy, Type},
    CheckedProject, Diagnostic,
};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn packed_word_family_binds_exact_eager_operands_and_named_opcodes() {
    let cases = [
        ("BitAndInt32", "simd.and_i32", "a(), b()", 2),
        ("BitOrInt32", "simd.or_i32", "a(), b()", 2),
        ("BitXorInt32", "simd.xor_i32", "a(), b()", 2),
        ("BitNotInt32", "simd.not_i32", "a()", 1),
        ("BitSelectInt32", "simd.bitselect_i32", "a(), b(), c()", 3),
        ("ShiftLeftInt32", "simd.shl_i32", "a(), 0", 1),
        ("ShiftRightLogicalInt32", "simd.shr_logical_i32", "a(), 7", 1),
        ("ShiftRightArithmeticInt32", "simd.shr_arithmetic_i32", "a(), 31", 1),
    ];
    let mut source = String::from(
        "fn a() -> int32x4 { return Simd.Int32x4(1, 1, 1, 1); }\n\
         fn b() -> int32x4 { return Simd.Int32x4(2, 2, 2, 2); }\n\
         fn c() -> int32x4 { return Simd.Int32x4(3, 3, 3, 3); }\n",
    );
    for (ordinal, (name, _, args, _)) in cases.into_iter().enumerate() {
        writeln!(source, "fn f{ordinal}() -> int32x4 {{ return Simd.{name}({args}); }}").unwrap();
    }
    let p = check(&source).unwrap();
    for (ordinal, (name, code, _, runtime_arity)) in cases.into_iter().enumerate() {
        let body = p.functions[&format!("m0::f{ordinal}")].body.as_ref().unwrap();
        let [Stmt::Return { value: Some(expr), .. }] = body.stmts.as_slice() else {
            panic!("one checked return");
        };
        let resolution = &p.resolutions[expr.id as usize];
        let Res::Simd { op } = resolution else { panic!("concrete SIMD opcode"); };
        assert_eq!(op.name(), format!("Simd.{name}"));
        assert_eq!(op.opcode(), code);
        assert!(op.int32_word_op() && !op.integer_mask_pipeline());
        assert_eq!(op.effect(), SimdEffect::Value);
        assert!(op.memory().is_none());
        assert_eq!(p.types[expr.id as usize], Type::Int32x4);
        let call = Call::lower(expr, resolution).unwrap();
        assert!(matches!(call.target, CallTarget::Simd(target) if target == *op));
        assert_eq!(call.arguments().len(), op.signature().0.len());
        let want: Vec<_> = call.arguments()[..runtime_arity].iter().map(|x| x.id).collect();
        assert_eq!(call.operands().map(|x| x.id).collect::<Vec<_>>(), want);
        for &operand in &want {
            assert_eq!(p.types[operand as usize], Type::Int32x4);
            assert!(matches!(p.resolutions[operand as usize], Res::Fn { .. }));
        }
        if matches!(op, SimdOp::Int32WordShift(_)) {
            let count = call.arguments()[1].id as usize;
            assert_eq!(p.types[count], Type::Int(IntTy::I32));
        }
    }
}

#[test]
fn all_static_shift_counts_keep_direction_and_checked_width() {
    let kinds = [
        ("ShiftLeftInt32", SimdWordShiftKind::Left),
        ("ShiftRightLogicalInt32", SimdWordShiftKind::RightLogical),
        ("ShiftRightArithmeticInt32", SimdWordShiftKind::RightArithmetic),
    ];
    for (name, kind) in kinds {
        let mut source = String::from("fn f(v: int32x4) {\n");
        for count in 0u8..32 {
            writeln!(source, "Simd.{name}(v, {count});").unwrap();
        }
        source.push_str("}\n");
        let p = check(&source).unwrap();
        let body = p.functions["m0::f"].body.as_ref().unwrap();
        assert_eq!(body.stmts.len(), 32);
        for (count, stmt) in body.stmts.iter().enumerate() {
            let Stmt::Expr(expr) = stmt else { panic!("direct checked call"); };
            let res = &p.resolutions[expr.id as usize];
            let Res::Simd { op: SimdOp::Int32WordShift(shift) } = res else {
                panic!("checked shift immediate, not a generic call");
            };
            assert_eq!(shift.kind(), kind);
            assert_eq!(usize::from(shift.count()), count);
            assert_eq!(Call::lower(expr, res).unwrap().operands().count(), 1);
        }
    }
}

#[test]
fn packed_words_retain_concrete_policy_and_refuse_dynamic_shifts() {
    for (source, code) in [
        ("fn f(v: int32x4, n: int32) { Simd.ShiftLeftInt32(v, n); }", "E_SIMD_SHIFT_COUNT"),
        ("fn f(v: int32x4) { Simd.ShiftRightLogicalInt32(v, 32); }", "E_SIMD_SHIFT_COUNT"),
        ("fn f(v: int32x4) { Simd.ShiftRightArithmeticInt32(v, -1); }", "E_SIMD_SHIFT_COUNT"),
        ("fn f(v: int32x4) { Simd.ShiftLeftInt32(v, 1.0); }", "E_SIMD_SHIFT_COUNT"),
        ("fn f(v: any) { Simd.BitNotInt32(v); }", "E_SIMD_WORD_TYPE"),
        ("fn f(v: float32x4) { Simd.BitAndInt32(v, v); }", "E_SIMD_WORD_TYPE"),
        ("fn f(v: int32x4) { Simd.BitSelectInt32(v, 0, v); }", "E_SIMD_WORD_TYPE"),
        ("async fn f() { Simd.BitNotInt32(Simd.Int32x4(0, 0, 0, 0)); }", "E_SIMD_WORD_SCOPE"),
        ("@NoAlloc fn f(v: int32x4) -> int32x4 { return Simd.BitNotInt32(v); } fn main() {}", "E_EFFECT_UNPROVEN"),
    ] {
        let errors = check(source).expect_err("static refusal only");
        assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)), "{source}\n{errors:?}");
    }
    let source = "fn f(v: int32x4) { Simd.BitXorInt32(v); }";
    assert!(check(source).expect_err("arity remains exact").iter()
        .any(|d| d.message.contains("expects 2 argument")));

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("simd-word-policy", "main.wang");
    manifest.modules.allow = vec!["Simd".into()];
    manifest.modules.deny = vec!["Simd".into()];
    let project = Project {
        root: root.clone(), entry: root.join("main.wang"), manifest, single_file: true,
    };
    let source = "fn f(v: int32x4) -> int32x4 { return Simd.BitNotInt32(v); } fn main() {}";
    let errors = build_script(&project, None, source.into(), ScriptInput::None)
        .err().expect("Simd remains the required module");
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{errors:?}");
}
