//! Check instruction widths independently of their consumers. Nothing is executed.
use wang_core::{
    ast::BinOp,
    checker::Res,
    driver::build_sources,
    ir::{Code, Integer},
    types::{IntTy, Type, UIntTy},
};

fn plans(source: &str) -> Vec<(BinOp, Integer, Type)> {
    let program = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    program
        .resolutions
        .iter()
        .zip(&program.types)
        .filter_map(|(res, ty)| {
            let Res::Compute { op } = res else { return None };
            let Code::Binary(operator) = op.code else { return None };
            Some((operator, op.integer.expect("integer operation"), ty.clone()))
        })
        .collect()
}

#[test]
fn checked_width_precedes_widening_for_all_five_operators() {
    for (width, destination) in [
        (Integer::Signed(IntTy::I8), Type::Int(IntTy::I64)),
        (Integer::Signed(IntTy::I16), Type::Int(IntTy::I64)),
        (Integer::Signed(IntTy::I32), Type::Int(IntTy::I64)),
        (Integer::Unsigned(UIntTy::U8), Type::UInt(UIntTy::U64)),
        (Integer::Unsigned(UIntTy::U16), Type::UInt(UIntTy::U64)),
        (Integer::Unsigned(UIntTy::U32), Type::UInt(UIntTy::U64)),
    ] {
        let ty = width.ty();
        let source = format!(
            "fn add(a:{ty},b:{ty})->{destination} {{ return a+b; }}
             fn sub(a:{ty},b:{ty})->{destination} {{ return a-b; }}
             fn mul(a:{ty},b:{ty})->{destination} {{ return a*b; }}
             fn div(a:{ty},b:{ty})->{destination} {{ return a/b; }}
             fn rem(a:{ty},b:{ty})->{destination} {{ return a%b; }}"
        );
        let actual = plans(&source);
        assert_eq!(actual.len(), 5, "{actual:?}");
        for op in [BinOp::Add, BinOp::Sub, BinOp::Mul, BinOp::Div, BinOp::Mod] {
            assert!(actual.contains(&(op, width, destination.clone())), "{actual:?}");
        }
    }
}

#[test]
fn nested_binding_and_argument_keep_their_own_operation_widths() {
    let actual = plans(
        r#"
fn target(value: int32) -> int32 { return value; }
fn nested(a: int8, b: int8, c: int16) -> int64 { return (a + b) * c; }
fn bind(a: uint8, b: uint16) -> uint32 { let n: uint32 = a - b; return n; }
fn forward(a: int16, b: int16) -> int32 { return target(a / b); }
"#,
    );
    assert_eq!(actual.len(), 4);
    assert!(actual.contains(&(BinOp::Add, Integer::Signed(IntTy::I8), Type::Int(IntTy::I16))));
    assert!(actual.contains(&(BinOp::Mul, Integer::Signed(IntTy::I16), Type::Int(IntTy::I64))));
    assert!(actual.contains(&(BinOp::Sub, Integer::Unsigned(UIntTy::U16), Type::UInt(UIntTy::U32))));
    assert!(actual.contains(&(BinOp::Div, Integer::Signed(IntTy::I16), Type::Int(IntTy::I32))));
}

#[test]
fn wider_operands_and_contextual_literals_stay_wide() {
    for code in [
        "fn wide(a:int8,b:int64)->int64 { return a+b; }",
        "fn wide(a:int8,b:int8)->int64 { return (a as int64)+b; }",
        "fn wide(a:int8)->int64 { return a+1; }",
    ] {
        assert_eq!(
            plans(code),
            [(BinOp::Add, Integer::Signed(IntTy::I64), Type::Int(IntTy::I64))]
        );
    }
    for expr in ["a+18446744073709551615", "18446744073709551615+a"] {
        let code = format!("fn wide(a:uint8)->uint64 {{ return {expr}; }}");
        assert_eq!(
            plans(&code),
            [(BinOp::Add, Integer::Unsigned(UIntTy::U64), Type::UInt(UIntTy::U64))]
        );
    }
}

#[test]
fn implicit_narrowing_mixed_sign_and_out_of_range_context_still_fail() {
    for (source, expected) in [
        ("fn bad(a:int16,b:int8)->int8 { return a+b; }", "expected `int8`, found `int16`"),
        ("fn bad(a:uint32,b:uint16)->uint16 { return a+b; }", "expected `uint16`, found `uint32`"),
        ("fn bad(a:int8,b:uint8)->int64 { return a+b; }", "expected `int64`, found `uint8`"),
        ("fn bad(a:uint8)->uint8 { return a+256; }", "does not fit in `uint8`"),
    ] {
        let errors =
            build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
        assert!(
            errors.iter().any(|error| error.message.contains(expected)),
            "{errors:?}"
        );
    }
}
