use wang_core::ast::ExprKind;
use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, AssertionFailure, AssertionInput, Call, Statement};

#[test]
fn resolved_assertions_expose_ordered_operands_and_their_failure_reasons() {
    let source = r#"
fn local() {}
fn main() {
    Assert(false);
    AssertEq(12, 34);
    AssertNe(56, 78);
    local();
}
"#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let function = &project.functions[&project.main_key().unwrap()];
    let body = executable_body(&project, function).unwrap().unwrap();
    let mut assertions = body.instructions.iter().map(|instruction| {
        let Statement::Evaluate(expr) = &instruction.op else {
            panic!("expected expression");
        };
        Call::lower(expr, &project.resolutions[expr.id as usize])
            .unwrap()
            .assertion()
            .unwrap()
    });

    let condition = assertions.next().unwrap().unwrap();
    assert_eq!(condition.failure, AssertionFailure::FalseCondition);
    assert!(matches!(condition.input, AssertionInput::Condition(_)));
    assert!(matches!(
        condition.operands().next().unwrap().kind,
        ExprKind::Bool(false)
    ));

    for (failure, expected, a, b) in [
        (AssertionFailure::ValuesDiffer, true, 12, 34),
        (AssertionFailure::ValuesEqual, false, 56, 78),
    ] {
        let plan = assertions.next().unwrap().unwrap();
        assert_eq!(plan.failure, failure);
        assert_eq!(plan.failure.expected(), expected);
        let [left, right] = plan.operands().collect::<Vec<_>>()[..] else {
            panic!("expected two operands");
        };
        assert!(matches!(left.kind, ExprKind::Int(n) if n == a));
        assert!(matches!(right.kind, ExprKind::Int(n) if n == b));
    }
    assert!(assertions.next().unwrap().is_none());
}
