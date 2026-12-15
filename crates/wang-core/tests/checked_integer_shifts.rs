//! Inspect checked shift descriptors and diagnostics; do not execute rejected source.
use std::{path::PathBuf, sync::Arc};
use wang_core::{
    ast::{Expr, ExprKind, Stmt},
    checker::Res,
    driver::{build_script, build_sources},
    ir::{Call, CallTarget, Integer, IntegerShiftOp},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    source::Span,
    types::{IntTy, Type, UIntTy},
    CheckedProject, Diagnostic,
};

fn checked(text: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), text.into())])
}

fn returned<'a>(project: &'a CheckedProject, name: &str) -> &'a Expr {
    let [Stmt::Return { value: Some(expr), .. }] =
        project.functions[&format!("m0::{name}")].body.as_ref().unwrap().stmts.as_slice()
    else {
        panic!("expected one return expression for {name}");
    };
    expr
}

#[test]
fn shifts_keep_the_input_width_before_even_a_wider_destination() {
    for (integer, destination, right, count) in [
        (Integer::Signed(IntTy::I8), IntTy::I64.name(), IntegerShiftOp::ArithmeticRight, 7u8),
        (Integer::Signed(IntTy::I16), IntTy::I64.name(), IntegerShiftOp::ArithmeticRight, 15),
        (Integer::Signed(IntTy::I32), IntTy::I64.name(), IntegerShiftOp::ArithmeticRight, 31),
        (Integer::Signed(IntTy::I64), IntTy::I64.name(), IntegerShiftOp::ArithmeticRight, 63),
        (Integer::Unsigned(UIntTy::U8), UIntTy::U64.name(), IntegerShiftOp::LogicalRight, 7),
        (Integer::Unsigned(UIntTy::U16), UIntTy::U64.name(), IntegerShiftOp::LogicalRight, 15),
        (Integer::Unsigned(UIntTy::U32), UIntTy::U64.name(), IntegerShiftOp::LogicalRight, 31),
        (Integer::Unsigned(UIntTy::U64), UIntTy::U64.name(), IntegerShiftOp::LogicalRight, 63),
    ] {
        let ty = integer.ty();
        let project = checked(&format!(
            "fn shift_left(n: {ty}) -> {destination} {{ return Math.ShiftLeft(n, {count}); }}
             fn shift_right(n: {ty}) -> {destination} {{ return Math.ShiftRight(n, {count}); }}"
        )).unwrap();
        for (function, expected) in [("shift_left", IntegerShiftOp::Left), ("shift_right", right)] {
            let expr = returned(&project, function);
            let call = Call::lower(expr, &project.resolutions[expr.id as usize]).unwrap();
            let CallTarget::IntegerShift(op) = call.target else { panic!("expected checked shift") };
            assert_eq!((op.integer(), op.operation(), op.count()), (integer, expected, count));
            assert_eq!(project.types[expr.id as usize].to_string(), destination);
            assert_eq!(call.arguments().len(), 2);
            let operands: Vec<_> = call.operands().collect();
            assert_eq!(operands.len(), 1);
            assert_eq!(operands[0].id, call.arguments()[0].id);
            assert_eq!(project.types[operands[0].id as usize], ty);
        }
    }
}

#[test]
fn shift_descriptor_is_bound_to_the_call_and_its_original_literal() {
    let project = checked("fn sample(x: int8) -> int64 { return Math.ShiftLeft(x, 7); }").unwrap();
    let expr = returned(&project, "sample");
    let res = &project.resolutions[expr.id as usize];
    assert!(matches!(res, Res::IntegerShift { .. }));
    assert!(Call::lower(expr, res).is_some());
    for (arg, replacement) in [(0, None), (1, Some(0)), (1, Some(8)), (1, None)] {
        let mut wrong = expr.clone();
        let wrong_id = wrong.id;
        let ExprKind::Call { args, .. } = &mut wrong.kind else { panic!("not a call") };
        if let Some(bits) = replacement {
            args[arg].kind = ExprKind::Int(bits);
        } else {
            args[arg].id = wrong_id;
        }
        assert!(Call::lower(&wrong, res).is_none());
    }
}

#[test]
fn rejects_invalid_count_or_non_integer_shape_before_execution() {
    for (source, code, excerpt) in [
        ("fn bad(n: int8) { Math.ShiftLeft(n, -1); }", "E_SHIFT_COUNT", "-1"),
        ("fn bad(n: int8) { Math.ShiftLeft(n, 8); }", "E_SHIFT_COUNT", "8"),
        ("fn bad(n: int64) { Math.ShiftRight(n, 64); }", "E_SHIFT_COUNT", "64"),
        ("fn bad(n: int32, index: int32) { Math.ShiftLeft(n, index); }", "E_SHIFT_COUNT", "index"),
        ("fn bad(n: uint32) { Math.ShiftRight(n, 3 + 1); }", "E_SHIFT_COUNT", "3 + 1"),
        ("fn bad(n: uint8) { Math.ShiftRight(n, 2.0); }", "E_SHIFT_COUNT", "2.0"),
        ("fn bad(flag: bool) { Math.ShiftLeft(flag, 1); }", "E_SHIFT_TYPE", "flag"),
        ("fn bad(n: any) { Math.ShiftRight(n, 1); }", "E_SHIFT_TYPE", "n"),
        ("fn main() { Math.ShiftRight(3, 1); }", "E_SHIFT_TYPE", "3"),
    ] {
        let errors = checked(source).expect_err(source);
        let start = source.rfind(excerpt).unwrap();
        let span = Span::new(start, start + excerpt.len());
        assert!(
            errors.iter().any(|d| d.code.as_deref() == Some(code) && d.span == Some(span)),
            "{errors:?}"
        );
    }
    let errors = checked("fn bad(x: int16) -> int8 { return Math.ShiftLeft(x, 1); }").unwrap_err();
    assert!(errors.iter().any(|d| d.message.contains("expected `int8`, found `int16`")), "{errors:?}");
    let errors = checked("fn bad(x: int8) -> uint8 { return Math.ShiftRight(x, 1); }").unwrap_err();
    assert!(errors.iter().any(|d| d.message.contains("expected `uint8`, found `int8`")), "{errors:?}");
}

#[test]
fn math_policy_and_user_methods_do_not_devolve_into_shift_authority() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("shift-policy", "main.wang");
    manifest.modules.allow = vec!["Math".into()];
    manifest.modules.deny = vec!["Math".into()];
    let project = Project {
        root: root.clone(),
        entry: root.join("main.wang"),
        manifest,
        single_file: true,
    };
    let builtin = "fn shift(n: uint32) -> uint32 { return Math.ShiftLeft(n, 31); } fn main() {}";
    let denied = build_script(&project, None, builtin.into(), ScriptInput::None)
        .err().expect("shift must keep the Math module check");
    assert!(denied.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{denied:?}");

    let source = r#"
class LocalMath {
    seed: int32;

    fn ShiftRight(count: int32) -> int32 { return self.seed + count; }
}
fn shadow(Math: LocalMath, count: int32) -> int32 { return Math.ShiftRight(count); }
fn nested(items: List<List<int>>) -> List<List<int>> { return items; }
fn main() {}
"#;
    let (build, _) = build_script(&project, None, source.into(), ScriptInput::None).unwrap();
    let shadow = &build.program;
    let expression = returned(shadow, "shadow");
    assert!(matches!(shadow.resolutions[expression.id as usize], Res::UserMethod { .. }));
    assert!(!shadow.resolutions.iter().any(|r| matches!(r, Res::IntegerShift { .. })));
    assert!(matches!(shadow.functions["m0::nested"].ret, Type::List(_)));
}
