use wang_core::{codegen, driver::build_sources};

#[test]
fn fixed_calls_do_not_materialize_argument_vectors() {
    let src = include_str!("../../../tests/call-arguments.test.wang");
    let files = [("main.wang".to_owned(), src.to_owned())];
    let program = build_sources("main.wang", &files).expect("fixture must type check");
    let cpp = codegen::generate_with_plugins(&program, false).unwrap();
    let (_, generated) = cpp.split_once("static WValue fn_").unwrap();
    assert!(generated.contains("fn_m0__retained(WArgs a)"));
    assert!(generated.contains("w_method("));
    assert!(generated.contains("w_builtin("));
    assert!(!generated.contains("std::vector<WValue>{"));
}
