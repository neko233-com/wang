use wang_core::ast::{BinOp, ExprKind};
use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, QueueEqualityPlan, Statement, NATIVE_QUEUE_EQUALITY_ERROR};
use wang_core::{BufferHost, Type, Vm};

#[test]
fn checked_queue_equality_uses_fifo_order_and_preserves_the_rings() {
    let source = include_str!("../../../tests/fixtures/checked-queue-equality.wang");
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let function = &checked.functions["m0::order_matches"];
    let body = executable_body(&checked, function).unwrap().unwrap();
    let Statement::Return(Some(expr)) = &body.instructions[0].op else { panic!("queue equality return") };
    let ExprKind::Binary { op, left, right } = &expr.kind else { panic!("queue comparison") };
    let plan = QueueEqualityPlan::lower(*op, &checked.types[left.id as usize], &checked.types[right.id as usize])
        .unwrap().unwrap();
    assert_eq!(plan.element(), &Type::Int(wang_core::types::IntTy::I32));
    assert!(plan.result(true));
    let function = &checked.functions["m0::same_f64_fifo"];
    let body = executable_body(&checked, function).unwrap().unwrap();
    let Statement::Return(Some(expr)) = &body.instructions[0].op else { panic!("float64 queue equality return") };
    let ExprKind::Binary { op, left, right } = &expr.kind else { panic!("float64 queue comparison") };
    let plan = QueueEqualityPlan::lower(*op, &checked.types[left.id as usize], &checked.types[right.id as usize])
        .unwrap().unwrap();
    assert_eq!(plan.element(), &Type::Float(wang_core::types::FloatTy::F64));
    for ty in [Type::Any, Type::Float(wang_core::types::FloatTy::F32), Type::Queue(Box::new(Type::Bool))] {
        let queue = Type::Queue(Box::new(ty));
        assert_eq!(QueueEqualityPlan::lower(BinOp::Eq, &queue, &queue).unwrap_err(), NATIVE_QUEUE_EQUALITY_ERROR);
    }
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "queue left\nqueue right\nqueue equality: logical FIFO and exact bytes\n");

    // The narrow native carrier does not reduce existing VM semantics.
    let vm_only = include_str!("../../../tests/fixtures/checked-queue-equality-unproved.wang");
    let checked = build_sources("main.wang", &[("main.wang".into(), vm_only.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}
