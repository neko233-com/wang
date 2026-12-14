use wang_core::{driver::build_sources, BufferHost, Value, Vm};

#[test]
fn rejects_bad_operands_and_arity_with_source_spans() {
    for (source, message) in [
        ("fn main() { Math.Float64ToBits(\"number\"); }", "expected `float64`"),
        ("fn main() { Math.Float64FromBits(1.25); }", "expected `uint64`"),
        ("fn main() { Math.Float64FromBits(1, 2); }", "expects 1 argument(s), found 2"),
    ] {
        let diagnostics = build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect_err(source);
        assert!(diagnostics.iter().any(|d| d.span.is_some() && d.message.contains(message)), "{diagnostics:?}");
    }
}

#[test]
fn preserves_the_full_unsigned_word_and_canonicalizes_nan_without_floating_comparison() {
    let source = r#"
let negative_zero = Math.Float64ToBits(-0.0);
let least = Math.Float64FromBits(1);
let negative_nan = Math.Float64FromBits((-1407374883553278) as uint64);
let nan_word = Math.Float64ToBits(negative_nan);
fn main() {}
"#;
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    assert!(matches!(vm.globals()["m0::negative_zero"], Value::UInt(0x8000_0000_0000_0000)));
    assert!(matches!(vm.globals()["m0::nan_word"], Value::UInt(0x7ff8_0000_0000_0000)));
    let Value::Float(least) = vm.globals()["m0::least"] else {
        panic!("expected a float");
    };
    let Value::Float(nan) = vm.globals()["m0::negative_nan"] else {
        panic!("expected a float");
    };
    assert_eq!(least.to_bits(), 1);
    assert_eq!(nan.to_bits(), 0x7ff8_0000_0000_0000);
}
