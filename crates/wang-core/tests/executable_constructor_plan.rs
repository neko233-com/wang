use wang_core::ast::ExprKind;
use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, ConstructorPlan, Statement};
use wang_core::types::IntTy;
use wang_core::Type;

#[test]
fn reordered_constructor_plan_keeps_declared_indices_and_types() {
    let source = "class C { a: int32; b: bool; } fn main() { let x = new C { b: true, a: 11 }; }";
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let function = &checked.functions[&checked.main_key().unwrap()];
    let block = executable_body(&checked, function).unwrap().unwrap();
    let Statement::Bind { init, .. } = &block.instructions[0].op else {
        panic!("expected constructor binding");
    };
    let plan = ConstructorPlan::lower(&checked, init).unwrap();
    assert!(!plan.definition.is_value);
    let fields = plan.initializers().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(fields.len(), 2);
    assert_eq!((fields[0].index, fields[0].name, fields[0].ty), (0, "a", &Type::Int(IntTy::I32)));
    assert!(matches!(fields[0].expression.kind, ExprKind::Int(11)));
    assert_eq!((fields[1].index, fields[1].name, fields[1].ty), (1, "b", &Type::Bool));
    assert!(matches!(fields[1].expression.kind, ExprKind::Bool(true)));
}

#[test]
fn checker_rejects_missing_duplicate_and_unknown_initializers() {
    for (initializer, expected) in [
        ("a: 1", "missing field"),
        ("a: 1, a: 2, b: false", "initialized more than once"),
        ("a: 1, b: true, c: 2", "has no field"),
    ] {
        let source = format!("class C {{ a: int32; b: bool; }} fn main() {{ let x = new C {{ {initializer} }}; }}");
        let errors = build_sources("main.wang", &[("main.wang".into(), source)])
            .unwrap_err();
        assert!(errors.iter().any(|error| error.message.contains(expected)), "{errors:?}");
    }
}
