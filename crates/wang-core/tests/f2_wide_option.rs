use wang_core::{
    driver::build_sources,
    types::{InlineFamily, InlineSum, InlineVariant, SumCarrier, SumPayload, SumWidth},
    value::InlineSumValue,
    BufferHost, Value, Vm,
};

#[test]
fn split_option_preserves_every_payload_without_expanding_the_vm_word_carrier() {
    let layout = InlineSum::Option(SumPayload::Unsigned(SumWidth::W64));
    assert_eq!(layout.carrier(), SumCarrier::SplitU64);
    let vm_layout = std::mem::size_of::<InlineSumValue>();
    assert!(vm_layout <= 16);
    #[cfg(target_pointer_width = "64")]
    assert_eq!(vm_layout, 16);
    let none = InlineSumValue::new(layout, InlineVariant::None, None).unwrap();
    assert_eq!(none.split_words(), Some((0, 0)));
    assert!(none.payload().is_none());
    for bits in [0, u64::from(u32::MAX), 1u64 << 63, u64::MAX] {
        let present =
            InlineSumValue::new(layout, InlineVariant::Some, Some(&Value::UInt(bits))).unwrap();
        assert_eq!(present.split_words(), Some((bits, 1)));
        assert_ne!(present, none);
        assert!(matches!(present.payload(), Some(Value::UInt(value)) if value == bits));
    }
    let small = InlineSumValue::new(
        InlineFamily::Option.default_layout(),
        InlineVariant::Some,
        Some(&Value::Bool(true)),
    )
    .unwrap();
    assert_eq!(small.bits(), 3);
    assert!(small.split_words().is_none());
}

#[test]
fn wide_option_is_still_an_internal_inline_scalar() {
    for (source, code) in [
        ("let g:Option<uint64> = Option.None();", "E_OPTION_CONTEXT"),
        ("class C { field: Option<uint64>; }", "E_OPTION_CONTEXT"),
        ("fn f(x:[Option<uint64>]) {}", "E_OPTION_CONTEXT"),
        (
            "fn f(x:Option<uint64>)->any { return x; }",
            "E_OPTION_CONTEXT",
        ),
        ("async fn f(x:Option<uint64>) {}", "E_OPTION_CONTEXT"),
        ("extern fn f(x:Option<uint64>);", "E_OPTION_CONTEXT"),
        ("fn f(x:Result<uint64,float64>) {}", "E_RESULT_PAYLOAD"),
        ("fn f(x:Option<string>) {}", "E_OPTION_PAYLOAD"),
    ] {
        let errors =
            build_sources("main.wang", &[("main.wang".into(), source.into())]).expect_err(source);
        assert!(
            errors.iter().any(|d| d.code.as_deref() == Some(code)),
            "{source}: {errors:?}"
        );
    }
    let negative = "fn f()->Option<uint64> { return Option.Some(-1); }";
    let errors = build_sources("main.wang", &[("main.wang".into(), negative.into())]).unwrap_err();
    assert!(
        errors.iter().any(|d| d.message.contains("does not fit")),
        "{errors:?}"
    );
}

#[test]
fn source_vm_executes_the_cross_module_split_option() {
    let project = build_sources(
        "main.wang",
        &[
            (
                "main.wang".into(),
                include_str!("../../../tests/f2-wide-option.test.wang").into(),
            ),
            (
                "fixtures/f2-wide-option/bridge.wang".into(),
                include_str!("../../../tests/fixtures/f2-wide-option/bridge.wang").into(),
            ),
        ],
    )
    .unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "full width Option passed\n");
}

#[test]
fn floating_options_keep_checked_payload_bits_and_ordinary_float_equality() {
    let program = build_sources(
        "main.wang",
        &[("main.wang".into(), include_str!("../../../tests/f2-float-option.wang").into())],
    ).expect("ordinary floating option fixture");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(),
        "2147483648\n1\n1069547520\n2143289344\n1\n0\n1\n0\n1\n\
         9223372036854775808\n1\n4609434218613702656\n9221120237041090560\n1\n0\n1\n0\n1\n"
    );

    // Type checking only: the Option lane must not promote Result, storage,
    // erasure, or foreign ABI to an executable contract.
    for (source, code) in [
        ("fn f(x:Result<float32,int32>) {}", "E_RESULT_PAYLOAD"),
        ("var slot:Option<float32> = Option.None();", "E_OPTION_CONTEXT"),
        ("fn f(x:Option<float64>)->any { return x; }", "E_OPTION_CONTEXT"),
        ("extern fn f(x:Option<float32>);", "E_OPTION_CONTEXT"),
    ] {
        let issues = build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect_err("nonordinary floating option context remains excluded");
        assert!(issues.iter().any(|issue| issue.code.as_deref() == Some(code)), "{issues:?}");
    }
}
