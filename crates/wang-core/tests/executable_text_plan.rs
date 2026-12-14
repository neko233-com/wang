use wang_core::ast::ExprKind;
use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, BufferText, Statement, TextOperand, TextPlan};
use wang_core::Type;

#[test]
fn text_plan_exposes_values_in_source_order() {
    let source = r#"fn render(a: bytes, b: memview) -> string { return "A={a}; B={b}"; } fn main() {}"#;
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let function = checked.functions.values().find(|f| f.name == "render").unwrap();
    let body = executable_body(&checked, function).unwrap().unwrap();
    let Statement::Return(Some(expr)) = &body.instructions[0].op else {
        panic!("expected text return");
    };
    let plan = TextPlan::lower(expr).unwrap();
    let names: Vec<_> = plan.operands().filter_map(|part| match part {
        TextOperand::Display(expr) => match &expr.kind {
            ExprKind::Ident(name) => Some(name.as_str()),
            _ => panic!("expected identifiers"),
        },
        TextOperand::Literal(_) => None,
    }).collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn typed_binary_display_does_not_include_pointers_or_require_utf8() {
    assert_eq!(BufferText::for_type(&Type::Bytes), Some(BufferText::Bytes));
    assert_eq!(BufferText::for_type(&Type::MemView), Some(BufferText::View));
    assert_eq!(BufferText::for_type(&Type::Ptr), None);
    assert_eq!(BufferText::for_type(&Type::Any), None);
    assert_eq!(BufferText::Bytes.render(&[0, 255, 128]), "b\"00ff80\"");
    assert_eq!(BufferText::View.render(&[255, 128]), "memview(2) b\"ff80\"");
}
