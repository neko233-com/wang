use wang_core::ast::{BinOp, ExprKind};
use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, set_equality::{SetEqualityPlan, SET_EQUALITY_ERROR}, Statement};
use wang_core::{BufferHost, Type, Vm};

#[test]
fn checked_scalar_set_equality_is_structural_and_evaluates_operands_once() {
    let source = include_str!("../../../tests/fixtures/checked-scalar-set-equality.wang");
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    for (name, result, key) in [
        ("wide_equal", true, Type::UInt(wang_core::types::UIntTy::U64)),
        ("text_differs", false, Type::Str),
    ] {
        let f = &checked.functions[&format!("m0::{name}")];
        let body = executable_body(&checked, f).unwrap().unwrap();
        let Statement::Return(Some(out)) = &body.instructions[0].op else { panic!("{name}"); };
        let ExprKind::Binary { op, left, right } = &out.kind else { panic!("{name}"); };
        let plan = SetEqualityPlan::lower(*op, &checked.types[left.id as usize],
            &checked.types[right.id as usize]).unwrap().unwrap();
        assert_eq!(*plan.key(), key);
        assert_eq!(plan.result(true), result);
    }
    let any = Type::Set(Box::new(Type::Any));
    assert_eq!(SetEqualityPlan::lower(BinOp::Eq, &any, &any).unwrap_err(), SET_EQUALITY_ERROR);
    let nested = Type::Set(Box::new(any));
    assert_eq!(SetEqualityPlan::lower(BinOp::Ne, &nested, &nested).unwrap_err(), SET_EQUALITY_ERROR);

    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "left\nright\nset-equality: checked scalar membership\n");
}
