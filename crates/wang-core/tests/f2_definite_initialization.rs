use wang_core::{
    checker::CheckedProject, driver::build_sources, host::BufferHost, source::Diagnostic, Vm,
};

fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".to_owned(), source.to_owned())])
}

#[test]
fn typed_global_handles_without_a_valid_default_require_an_initializer() {
    for ty in [
        "memview",
        "Channel<int>",
        "Task",
        "Cancellation",
        "rc<int>",
        "arc<int>",
        "weak<int>",
        "arenaref<int>",
    ] {
        let source = format!("var missing: {ty};\nfn main() {{}}");
        let errors = check(&source).expect_err(&source);
        assert_eq!(errors.len(), 1, "{source}: {errors:?}");
        assert_eq!(errors[0].code.as_deref(), Some("E_GLOBAL_INIT_REQUIRED"));
        let span = errors[0].span.expect("global declaration span");
        assert_eq!(
            &source[span.start as usize..span.end as usize],
            format!("var missing: {ty};")
        );
    }
}

#[test]
fn typed_local_bindings_require_the_existing_initializer_syntax() {
    for keyword in ["let", "val", "var"] {
        let source = format!("fn main() {{ {keyword} value: int; }}");
        let errors = check(&source).expect_err(&source);
        assert!(errors
            .iter()
            .any(|e| e.message.contains("expected `=` in variable declaration")));
    }
}

#[test]
fn every_constructor_alternative_has_to_initialize_its_fields() {
    for (value, expected) in [
        ("new Packet { first: 1 }", "missing field `second`"),
        (
            "new Packet { first: 1, first: 2, second: 3 }",
            "field `first` is initialized more than once",
        ),
        ("new Packet { first: 1, second: false }", "type mismatch"),
        (
            "new Packet { first: 1, second: 2, absent: 3 }",
            "has no field `absent`",
        ),
    ] {
        let source = r#"
class Packet { first: int; second: int; }
fn make(pick: bool) -> Packet {
    return match (pick) {
        true => new Packet { first: 0, second: 0 },
        false => $CASE,
    };
}
"#
        .replace("$CASE", value);
        let errors = check(&source).expect_err(&source);
        assert!(
            errors
                .iter()
                .any(|e| e.span.is_some() && e.message.contains(expected)),
            "{errors:?}"
        );
    }
}

#[test]
fn explicit_handle_initializers_are_still_allowed_in_vm() {
    let program = check(
        r#"
var count: int;
var source: bytes = b"abc";
var view: memview = source.View();
var root: rc<int> = Rc.New(41);
fn main() {
    Io.Println(count);
    Io.Println(view.Len());
    Io.Println(root.Get());
}
"#,
    )
    .expect("initialized globals");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "0\n3\n41\n");
}

#[test]
fn existing_class_and_enum_global_requirements_are_preserved() {
    for (source, expected) in [
        (
            "class Packet { n: int; } var packet: Packet;",
            "a struct global needs an initializer",
        ),
        (
            "enum Phase { Ready = 1 } var phase: Phase;",
            "an enum global needs an initializer",
        ),
    ] {
        let issues = check(source).expect_err(source);
        assert!(
            issues.iter().any(|issue| issue.message.contains(expected)),
            "{issues:?}"
        );
    }
}
