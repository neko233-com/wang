use wang_core::{driver::build_sources, BufferHost, Vm};

#[test]
fn ordinary_json_f64_vm_keeps_complete_text_and_checked_json_kinds() {
    let source = include_str!("../../../tests/fixtures/checked-json-f64.wang");
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    for (selector, expected) in [
        (None, "json-f64-input\njson-f64: ok\n"),
        (Some("outside"), "json-f64: vm-wide\n"),
    ] {
        let host = BufferHost { args: selector.into_iter().map(str::to_owned).collect(), ..BufferHost::new() };
        let mut vm = Vm::new(host);
        vm.load(project.clone(), false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), expected);
    }
    for (selector, expected) in [
        ("bool", "json value is not a number"),
        ("null", "json value is not a number"),
        ("array", "json value is not a number"),
        ("object", "json value is not a number"),
        ("nonfinite", "json value is not a number"),
        ("suffix", "cannot parse ` 12.5e-1x ` as f64"),
    ] {
        let host = BufferHost { args: vec![selector.into()], ..BufferHost::new() };
        let mut vm = Vm::new(host);
        vm.load(project.clone(), false).unwrap();
        let errors = vm.run().unwrap_err();
        assert_eq!(errors.len(), 1, "{selector}: {errors:?}");
        assert_eq!(errors[0].message, format!("runtime error: {expected}"));
        assert!(vm.host().take_out().is_empty());
    }
}
