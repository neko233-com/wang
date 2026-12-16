use wang_core::{driver::build_sources, BufferHost, Value, Vm};

#[test]
fn unsigned_context_rejects_negative_literals_at_the_whole_signed_span() {
    for (body, written, width) in [
        ("fn main() { let v: uint8 = -1; }", "-1", "uint8"),
        ("fn main() { var v: uint16 = 0; v = -17; }", "-17", "uint16"),
        ("fn helper() -> uint32 { return -2; } fn main() {}", "-2", "uint32"),
        ("fn helper(v: uint32) {} fn main() { helper(-5); }", "-5", "uint32"),
        ("fn main() { let v: uint64 = -0xffff_ffff_ffff_ffff; }", "-0xffff_ffff_ffff_ffff", "uint64"),
        ("fn main() { let v: uint64 = -9223372036854775808; }", "-9223372036854775808", "uint64"),
    ] {
        let source = format!("// 中文\n{body}");
        let errors = build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
        let range = errors.iter()
            .find(|error| error.code.as_deref() == Some("E_INT_LITERAL_RANGE"))
            .unwrap_or_else(|| panic!("{body}: {errors:?}"));
        let span = range.span.unwrap();
        assert_eq!(&source[span.start as usize..span.end as usize], written, "{body}");
        assert!(range.message.contains(&format!("does not fit in `{width}`")), "{range:?}");
    }

    let source = "fn main() { let v: uint8 = -(-(-1)); }";
    let errors = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
    assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_INT_LITERAL_RANGE")
        && error.message.contains("integer literal `-1`")), "{errors:?}");
}

#[test]
fn unsigned_typed_negation_zero_and_explicit_wrapping_remain_valid() {
    let source = r#"
fn typed_operand(n: uint8) -> uint8 { return -n; }
fn explicit_cast() -> uint8 { return (-1) as uint8; }
fn negated_cast() -> uint8 { return -(1 as uint8); }
fn negated_zero() -> uint8 { return -0; }
fn even_signs() -> uint8 { return -(-255); }
fn even_wide() -> uint64 { return -(-18446744073709551615); }
fn subtract() -> uint8 { return 0 - 1; }
fn signed_minimum() -> int8 { return -128; }
fn main() {}
"#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    for (name, args, expected) in [
        ("typed_operand", vec![Value::UInt(1)], 255),
        ("explicit_cast", vec![], 255),
        ("negated_cast", vec![], 255),
        ("negated_zero", vec![], 0),
        ("even_signs", vec![], 255),
        ("even_wide", vec![], u64::MAX),
        ("subtract", vec![], 255),
    ] {
        let value = vm.run_function(0, name, args).unwrap();
        assert!(matches!(value, Value::UInt(actual) if actual == expected), "{name}: {value:?}");
    }
    assert!(matches!(vm.run_function(0, "signed_minimum", vec![]).unwrap(), Value::Int(-128)));
}

#[test]
fn binary_integer_context_uses_the_final_signed_literal_value() {
    let source = r#"
fn small(x: uint8) -> bool { return x < -(-1); }
fn eq_limit(x: uint8) -> bool { return -(-255) == x; }
fn minimum(x: int64) -> bool { return x == -(-(-9223372036854775808)); }
fn wrap_runtime(x: int8) -> int8 { return -x; }
fn main() {}
"#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    for (name, arg, expected) in [
        ("small", Value::UInt(0), true),
        ("small", Value::UInt(1), false),
        ("eq_limit", Value::UInt(255), true),
        ("minimum", Value::Int(i64::MIN), true),
    ] {
        assert!(matches!(vm.run_function(0, name, vec![arg]).unwrap(),
            Value::Bool(value) if value == expected), "{name}");
    }
    assert!(matches!(vm.run_function(0, "wrap_runtime", vec![Value::Int(-128)]).unwrap(),
        Value::Int(-128)));

    for (source, literal, message) in [
        ("fn bad(x: int8) -> bool { return x < -(-128); }", "-(-128)", "literal `128` does not fit in `int8`"),
        ("fn bad(x: int8) -> bool { return -(-128) <= x; }", "-(-128)", "literal `128` does not fit in `int8`"),
        ("fn bad() { let x: int8 = -(-128); }", "-(-128)", "literal `128` does not fit in `int8`"),
        ("fn bad(x: uint8) -> bool { return -(-(-1)) < x; }", "-(-(-1))", "literal `-1` does not fit in `uint8`"),
        ("fn bad(x: int64) -> bool { return x < -(-9223372036854775808); }",
            "-(-9223372036854775808)", "too large for int64"),
    ] {
        let errors = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
        assert!(errors.iter().any(|error| error.message.contains(message)
            && error.span.is_some_and(|span| &source[span.start as usize..span.end as usize] == literal.trim_end_matches(')'))),
            "{source}: {errors:?}");
    }
}

#[test]
fn concrete_float_peer_supplies_context_without_admitting_integer_overflow() {
    let source = r#"
fn float_right(x: float64) -> bool { return x == -(-9223372036854775808); }
fn float_left(x: float64) -> bool { return -(-9223372036854775808) == x; }
fn float_narrow(x: float32) -> bool { return -(-9223372036854775808) <= x; }
fn main() {}
"#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    for name in ["float_right", "float_left", "float_narrow"] {
        for (number, expected) in [(9223372036854775808.0, true), (0.0, false)] {
            assert!(matches!(vm.run_function(0, name, vec![Value::Float(number)]).unwrap(),
                Value::Bool(value) if value == expected), "{name}");
        }
    }

    for source in [
        "fn bad(x: int64) -> bool { return -(-9223372036854775808) == x; }",
        "fn bad(x: int64) -> bool { return x == -(-9223372036854775808); }",
        "fn bad() { let x = -(-9223372036854775808); }",
        "fn bad() -> int64 { return -(-9223372036854775808); }",
    ] {
        let errors = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
        assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_INT_LITERAL_RANGE")),
            "{source}: {errors:?}");
    }
}
