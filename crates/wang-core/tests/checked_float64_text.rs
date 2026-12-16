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
            "40\ntrue\n50\ntrue\n60\ntrue\n70\ntrue\n"
        )
    );
}
