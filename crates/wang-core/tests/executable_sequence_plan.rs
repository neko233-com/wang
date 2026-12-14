use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, IndexPlan, IndexStorage, SequenceKind, SequenceLiteralPlan, Statement};
use wang_core::{BufferHost, Vm};

#[test]
fn plans_carry_checked_sequence_identity_and_index_storage() {
    let source = "fn main() { let values: List<int> = [1, 2]; let chosen = values[1]; }";
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let f = &checked.functions[&checked.main_key().unwrap()];
    let body = executable_body(&checked, f).unwrap().unwrap();
    let Statement::Bind { init: literal, .. } = &body.instructions[0].op else {
        panic!("expected list literal");
    };
    let plan = SequenceLiteralPlan::lower(literal, &checked.types[literal.id as usize]).unwrap();
    assert_eq!(plan.kind, SequenceKind::List);
    assert_eq!(plan.kind.concrete_name(), Some("list"));
    assert_eq!(plan.items.len(), 2);
    assert_eq!(SequenceKind::ReadOnlyList.concrete_name(), None);
    let Statement::Bind { init: load, .. } = &body.instructions[1].op else {
        panic!("expected index load");
    };
    let plan = IndexPlan::lower(load, &checked.types).unwrap();
    assert!(matches!(plan.storage, IndexStorage::Sequence { .. }));
}

#[test]
fn concrete_list_recovers_identity_without_copying_existing_array_alias() {
    let source = r#"
        fn main() {
            let original: [int] = [1, 2];
            let erased: any = original;
            let list = erased as List<int>;
            AssertEq(Reflect.TypeOf(list), "list");
            AssertEq(Reflect.TypeOf(original), "array");
            list[0] = 8;
            AssertEq(original[0], 8);
        }
    "#;
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}

#[test]
fn window_read_fails_after_only_one_receiver_and_one_index() {
    let source = include_str!("fixtures/checked-index-window.wang");
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    let errors = vm.run().unwrap_err();
    assert!(errors.iter().any(|e| e.message.contains("out of bounds")));
    assert_eq!(vm.host().take_out(), "base\nindex\n");
}
