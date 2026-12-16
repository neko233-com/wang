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
        ("fn f(x:Result<float64,int32>) {}", "E_RESULT_PAYLOAD"),
        ("var slot:Option<float32> = Option.None();", "E_OPTION_CONTEXT"),
        ("fn f(x:Option<float64>)->any { return x; }", "E_OPTION_CONTEXT"),
        ("extern fn f(x:Option<float32>);", "E_OPTION_CONTEXT"),
    ] {
        let issues = build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect_err("nonordinary floating option context remains excluded");
        assert!(issues.iter().any(|issue| issue.code.as_deref() == Some(code)), "{issues:?}");
    }
}


#[test]
fn inferred_some_literals_keep_the_ordinary_scalar_width_and_payload_bits() {
    use wang_core::{checker::Res, ir::{executable_body, Statement}, types::FloatTy};
    let text = include_str!("../../../tests/fixtures/checked-option-literal-layouts.wang");
    let project = build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap();
    for (function, payload) in [
        ("small_upper", SumPayload::Signed(SumWidth::W32)),
        ("small_lower", SumPayload::Signed(SumWidth::W32)),
        ("wide_upper", SumPayload::Signed(SumWidth::W64)),
        ("wide_lower", SumPayload::Signed(SumWidth::W64)),
        ("decimal", SumPayload::Float(FloatTy::F64)),
        ("minus_zero", SumPayload::Float(FloatTy::F64)),
    ] {
        let f = &project.functions[&format!("m0::{function}")];
        let body = executable_body(&project, f).unwrap().unwrap();
        let Statement::Bind { init, .. } = &body.instructions[0].op else { panic!("unannotated local"); };
        let layout = InlineSum::Option(payload);
        assert_eq!(project.types[init.id as usize], layout.ty());
        assert!(matches!(project.resolutions[init.id as usize],
            Res::InlineSum { variant: InlineVariant::Some, layout: actual } if actual == layout));
    }
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, concat!(
        "2147483647\n-2147483648\n2147483648\n-9223372036854775808\n",
        "4609434218613702656\n9223372036854775808\n",
    ));

    for (invalid, code) in [
        ("fn f()->Option<int32> { return Option.Some(2147483648); }", "E_INT_LITERAL_RANGE"),
        ("fn f(){ let x = Option.Some(18446744073709551615); }", "E_INT_LITERAL_RANGE"),
        ("fn f()->Option<uint32> { return Option.Some(-1); }", "E_INT_LITERAL_RANGE"),
        ("fn f(){ let x:any = Option.Some(1.5); }", "E_OPTION_CONTEXT"),
        ("fn f(){ let x = Option.Some(b\"x\"); }", "E_OPTION_PAYLOAD"),
    ] {
        let errors = build_sources("main.wang", &[("main.wang".into(), invalid.into())]).unwrap_err();
        if code == "E_INT_LITERAL_RANGE" {
            assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)
                || d.message.contains("does not fit")), "{invalid}: {errors:?}");
        } else {
            assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)), "{invalid}: {errors:?}");
        }
    }
}
