use wang_core::builtins::call_builtin;
use wang_core::driver::build_sources;
use wang_core::value::Obj;
use wang_core::{BufferHost, Span, Value, Vm};

#[test]
fn dynamic_field_permissions_come_from_the_exact_receiver_not_its_display_name() {
    // Both calls share the same checked project. Looking up "Cell" by name
    // necessarily makes one of these two decisions wrong, in either map order.
    let project = build_sources(
        "main.wang",
        &[
            (
                "main.wang".into(),
                r#"
                import "other.wang" as other;
                class Cell { readonly score: int32; }
                fn frozen(field: string) -> bool {
                    let value = new Cell { score: 1 };
                    return Reflect.FieldSet(value, field, 42);
                }
                fn writable(field: string) -> int32 {
                    let value = new other.Cell { score: 2 };
                    if (Reflect.FieldSet(value, field, 42)) { return value.score; }
                    return 0 - value.score;
                }
                fn main() {}
            "#
                .into(),
            ),
            (
                "other.wang".into(),
                "pub class Cell { score: int32; }".into(),
            ),
        ],
    )
    .unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    let written = vm.run_function(0, "writable", vec![Value::str("score")]);
    let rejected = vm.run_function(0, "frozen", vec![Value::str("score")]);
    assert!(matches!(written, Ok(Value::Int(42))), "{written:?}");
    let errors = rejected.expect_err("a readonly field must not be changed");
    assert!(errors[0].message.contains("readonly"), "{errors:?}");
    let missing = vm.run_function(0, "writable", vec![Value::str("other")]);
    assert!(matches!(missing, Ok(Value::Int(-2))), "{missing:?}");
}

#[test]
fn unknown_or_inconsistent_receivers_are_rejected_before_mutation() {
    let project = build_sources(
        "main.wang",
        &[(
            "main.wang".into(),
            "class Cell { first: int32; score: int32; } fn main() {}".into(),
        )],
    )
    .unwrap();
    let key = project.reflection.find_type("Cell").unwrap().key.clone();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    for (identity, fields, expected) in [
        ("m999::Cell", vec![("first", 1), ("score", 2)], "class"),
        (key.as_str(), vec![("score", 2), ("first", 1)], "layout"),
        (key.as_str(), vec![("score", 2)], "not initialized"),
    ] {
        let object = Value::obj(Obj {
            key: identity.into(),
            name: "Cell".into(),
            fields: fields
                .into_iter()
                .map(|(name, v)| (name.into(), Value::Int(v)))
                .collect(),
        });
        let result = call_builtin(
            &mut vm,
            "Reflect.FieldSet",
            vec![object.clone(), Value::str("score"), Value::Int(42)],
            0,
            Span::default(),
        );
        let error = result.expect_err("must not guess a field or trust a display name");
        assert!(error.message.contains(expected), "{error:?}");
        let Value::Obj(handle) = object else {
            unreachable!()
        };
        assert!(matches!(handle.borrow().get("score"), Some(Value::Int(2))));
    }
}
