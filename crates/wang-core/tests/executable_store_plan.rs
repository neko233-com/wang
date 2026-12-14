use wang_core::ast::BinOp;
use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, Place, Statement, StoreValue};
use wang_core::{BufferHost, Vm};

#[test]
fn import_qualifier_is_a_static_store_destination() {
    let checked = build_sources(
        "main.wang",
        &[
            (
                "main.wang".into(),
                "import \"state.wang\" as state; fn main() { var Total = 8; state.Total += 2; AssertEq(Total, 8); AssertEq(state.Total, 3); }".into(),
            ),
            ("state.wang".into(), "pub var Total: int = 1;".into()),
        ],
    )
    .unwrap();
    let f = &checked.functions[&checked.main_key().unwrap()];
    let body = executable_body(&checked, f).unwrap().unwrap();
    let Statement::Assign(store) = &body.instructions[1].op else {
        panic!("expected store");
    };
    assert!(matches!(store.destination(), Place::Global { name: "Total", .. }));
    assert!(matches!(store.value_plan(), StoreValue::Compound { operator: BinOp::Add, .. }));
    assert_eq!(store.operands().count(), 2);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}

#[test]
fn operation_failure_stops_before_the_second_locator() {
    let source = include_str!("fixtures/compound-div-zero.wang");
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    let diagnostics = vm.run().unwrap_err();
    assert!(diagnostics.iter().any(|d| d.message.contains("division by zero")));
    assert_eq!(vm.host().take_out(), "locate\nrhs\n");
}

#[test]
fn immutable_targets_are_rejected_before_lowering() {
    for source in [
        "fn main() { let n = 1; n += 1; }",
        "class Box { readonly n: int; } fn main() { let box = new Box { n: 1 }; box.n = 2; }",
    ] {
        let diagnostics = build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap_err();
        assert!(diagnostics.iter().any(|d| d.message.contains("immutable") || d.message.contains("readonly")));
    }
}
