use wang_core::{driver::build_sources, BufferHost, Vm};

#[test]
fn ordinary_float64_text_keeps_unicode_trim_sign_and_effect_order() {
    let source = include_str!("../../../tests/fixtures/checked-float64-text-literals.wang");
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    vm.run().unwrap();
    assert_eq!(
        vm.host().take_out(),
        concat!(
            "true\ntrue\ntrue\n10\ntrue\n20\ntrue\n30\ntrue\n",
            "40\ntrue\n50\ntrue\n60\ntrue\n70\ntrue\n",
            "80\ntrue\n90\ntrue\n100\ntrue\n110\ntrue\n",
            "120\ntrue\n130\ntrue\n140\ntrue\n150\ntrue\n"
        )
    );
}

#[test]
fn ordinary_float64_text_refuses_invalid_tokens_without_continuing() {
    let cases = [
        (
            include_str!("../../../tests/fixtures/checked-float64-text-reject-suffix.wang"),
            "cannot parse `2.5junk` as f64",
        ),
        (
            include_str!("../../../tests/fixtures/checked-float64-text-reject-exponent.wang"),
            "cannot parse `1e+` as f64",
        ),
    ];
    for (source, message) in cases {
        let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let mut vm = Vm::new(BufferHost::new());
        vm.load(checked, false).unwrap();
        let failure = vm.run().expect_err("an invalid Float64 token must stop the program");
        assert!(failure.iter().any(|diagnostic| diagnostic.message == message));
        assert_eq!(vm.host().take_out(), "before\n");
    }
}
