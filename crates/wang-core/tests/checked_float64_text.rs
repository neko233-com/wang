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
            "120\ntrue\n130\ntrue\n140\ntrue\n150\ntrue\n",
            "160\ntrue\n170\ntrue\n180\ntrue\n190\ntrue\n200\ntrue\n210\ntrue\n",
            "220\ntrue\n230\ntrue\n240\ntrue\n250\ntrue\n",
            "260\ntrue\n270\ntrue\n280\ntrue\n290\ntrue\n"
        )
    );
}

#[test]
fn ordinary_float64_text_refuses_invalid_tokens_without_continuing() {
    let cases = [
        (
            include_str!("../../../tests/fixtures/checked-float64-text-reject-suffix.wang"),
            "runtime error: cannot parse `2.5junk` as f64",
        ),
        (
            include_str!("../../../tests/fixtures/checked-float64-text-reject-exponent.wang"),
            "runtime error: cannot parse `1e+` as f64",
        ),
    ];
    for (source, message) in cases {
        let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let mut vm = Vm::new(BufferHost::new());
        vm.load(checked, false).unwrap();
        let failure = vm.run().expect_err("an invalid Float64 token must stop the program");
        let actual: Vec<_> = failure.iter().map(|diagnostic| diagnostic.message.as_str()).collect();
        assert_eq!(actual.as_slice(), &[message], "unexpected parse diagnostic for {source}");
        assert_eq!(vm.host().take_out(), "before\n");
    }
}
