use wang_core::ast::ExprKind;
use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, Call, CallTarget, Statement};

#[test]
fn qualified_call_has_no_runtime_receiver() {
    let checked = build_sources(
        "main.wang",
        &[
            (
                "main.wang".into(),
                "import \"helpers.wang\" as helpers; fn main() { helpers.take(19); }".into(),
            ),
            ("helpers.wang".into(), "pub fn take(value: int) {}".into()),
        ],
    )
    .unwrap();
    let function = &checked.functions[&checked.main_key().unwrap()];
    let body = executable_body(&checked, function).unwrap().unwrap();
    let Statement::Evaluate(expr) = &body.instructions[0].op else {
        panic!("expected call");
    };
    let plan = Call::lower(expr, &checked.resolutions[expr.id as usize]).unwrap();
    assert!(matches!(plan.target, CallTarget::Function { name: "take", .. }));
    let operands: Vec<_> = plan.operands().collect();
    assert_eq!(operands.len(), 1);
    assert!(matches!(operands[0].kind, ExprKind::Int(19)));
}

#[test]
fn checker_rejects_invalid_calls_and_detached_targets() {
    for (source, expected) in [
        ("fn main() { unknown(); }", "unknown function"),
        ("fn take(value: int) {} fn main() { take(); }", "expects 1 argument"),
        (
            "extern fn foreign(value: int); fn main() { wang func foreign(1); }",
            "cannot spawn an `extern fn`",
        ),
        (
            "fn main() { wang func Io.Println(1); }",
            "supports free functions",
        ),
        (
            "class W { fn work() {} } fn main() { let w = new W {}; wang func w.work(); }",
            "supports free functions",
        ),
        ("fn main() { wang func 1 + 2; }", "expects a function call"),
    ] {
        let errors = build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains(expected)), "{errors:?}");
    }
}
