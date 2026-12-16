use wang_core::driver::build_sources;
use wang_core::reflection::{ConstructorError, DefaultConstructor, FieldDefault};

#[test]
fn reflection_class_may_have_defaults_but_must_not_use_void_as_typed_member() {
    let prefix = r#"
class Child { id: int32; }
class Parent { child: Child; }
class Instrument { channel: Channel<bool>; }
enum Mark { Ready = 7 }
class Port { current: Mark; }
class Parser<T> { input: T; }
class Simple { first: int32; value: uint32; }
"#;
    for (class, field, ty) in [
        ("Parent", "child", "Child"),
        ("Instrument", "channel", "Channel<bool>"),
        ("Port", "current", "Mark"),
    ] {
        let source = format!("{prefix}\n// 中文\nfn main() {{ Reflect.New(\"{class}\"); }}");
        let diagnostics =
            build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
        let error = diagnostics
            .iter()
            .find(|d| d.code.as_deref() == Some("E_REFLECT_INIT_REQUIRED"))
            .unwrap_or_else(|| panic!("{class}: {diagnostics:?}"));
        assert!(
            error.message.contains(&format!("{class}.{field}")),
            "{error:?}"
        );
        assert!(error.message.contains(ty), "{error:?}");
        let span = error.span.unwrap();
        assert_eq!(
            &source[span.start as usize..span.end as usize],
            format!("\"{class}\"")
        );
    }
    let source = format!("{prefix}\nfn main() {{ Reflect.New(\"Parser\"); }}");
    let diagnostics = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap_err();
    assert!(diagnostics
        .iter()
        .any(|d| d.code.as_deref() == Some("E_REFLECT_INIT_REQUIRED")
            && d.message.contains("concrete class")));

    let good = format!("{prefix}\nfn main() {{ Reflect.New(\"Simple\"); }}");
    let checked = build_sources("main.wang", &[("main.wang".into(), good)]).unwrap();
    let plan = DefaultConstructor::resolve("Simple", checked.structs.values()).unwrap();
    for ((name, _, kind), expected) in plan.fields().zip(["first", "value"]) {
        assert_eq!(name, expected);
        if name == "first" {
            assert!(matches!(kind, FieldDefault::SignedZero));
        } else {
            assert!(matches!(kind, FieldDefault::UnsignedZero));
        }
    }
}

#[test]
fn reflection_new_rejects_ambiguous_literal_in_either_module_order() {
    for imports in [
        r#"import "a.wang" as a; import "b.wang" as b;"#,
        r#"import "b.wang" as b; import "a.wang" as a;"#,
    ] {
        let main = format!("{imports}\n// 中文\nfn main() {{ Reflect.New(\"Cell\"); }}");
        for other in [
            "pub class Cell { a: int32; }",
            "pub class Cell { b: int32; }",
            "pub class Cell { channel: Channel<bool>; }",
            "pub class Cell<T> { value: T; }",
        ] {
            let errors = build_sources(
                "main.wang",
                &[
                    ("main.wang".into(), main.clone()),
                    ("a.wang".into(), "pub class Cell { a: int32; }".into()),
                    ("b.wang".into(), other.into()),
                ],
            )
            .unwrap_err();
            assert_eq!(errors.len(), 1, "{imports} {other}: {errors:?}");
            let error = &errors[0];
            assert_eq!(error.code.as_deref(), Some("E_REFLECT_AMBIGUOUS_TYPE"));
            assert_eq!(
                error.message,
                "ambiguous class name `Cell` in Reflect.New; construct the class explicitly using its import alias"
            );
            let span = error.span.unwrap();
            assert_eq!(&main[span.start as usize..span.end as usize], "\"Cell\"");
        }
    }
}

fn distinct_classes() -> [(String, String); 3] {
    [
        (
            "main.wang",
            include_str!("../../../tests/fixtures/reflect-distinct-classes/main.wang"),
        ),
        (
            "left.wang",
            include_str!("../../../tests/fixtures/reflect-distinct-classes/left.wang"),
        ),
        (
            "right.wang",
            include_str!("../../../tests/fixtures/reflect-distinct-classes/right.wang"),
        ),
    ]
    .map(|(name, source)| (name.into(), source.into()))
}

#[test]
fn reflection_new_resolver_uses_distinct_declaration_keys() {
    let project = build_sources("main.wang", &distinct_classes()).unwrap();
    let cells: Vec<_> = project
        .structs
        .values()
        .filter(|s| s.name == "Cell")
        .collect();
    assert_eq!(cells.len(), 2);
    let (a, b) = (cells[0], cells[1]);
    assert_ne!(a.module, b.module);
    assert_ne!(a.key, b.key);
    for order in [[a, b], [b, a]] {
        assert!(matches!(
            DefaultConstructor::resolve("Cell", order.into_iter()),
            Err(ConstructorError::AmbiguousClass(name)) if name == "Cell"
        ));
    }
    let repeated = DefaultConstructor::resolve("Cell", [a, a].into_iter()).unwrap();
    assert_eq!(repeated.definition().key, a.key);
}

#[test]
fn reflection_new_unique_class_keeps_its_checked_key() {
    let project = build_sources("main.wang", &distinct_classes()).unwrap();
    let metadata = project
        .reflection
        .types
        .iter()
        .find(|ty| ty.name == "Summary")
        .unwrap();
    let plan = DefaultConstructor::resolve("Summary", project.structs.values()).unwrap();
    assert_eq!(metadata.key, plan.definition().key);
    assert_eq!(plan.fields().count(), 1);
}

#[test]
fn reflection_new_value_struct_is_not_a_class_candidate() {
    let project = build_sources(
        "main.wang",
        &[
            (
                "main.wang".into(),
                r#"import "lib.wang" as lib; struct Cell { a: int32; } fn main() { Reflect.New("Cell"); }"#
                    .into(),
            ),
            ("lib.wang".into(), "pub class Cell { b: int32; }".into()),
        ],
    )
    .unwrap();
    let plan = DefaultConstructor::resolve("Cell", project.structs.values()).unwrap();
    assert!(!plan.definition().is_value);
    assert_eq!(plan.fields().next().unwrap().0, "b");
    let values = project.structs.values().filter(|s| s.is_value);
    assert!(matches!(
        DefaultConstructor::resolve("Cell", values),
        Err(ConstructorError::ValueStruct)
    ));
    assert!(matches!(
        DefaultConstructor::resolve("Missing", project.structs.values()),
        Err(ConstructorError::UnknownClass(name)) if name == "Missing"
    ));
}

#[test]
fn reflective_constructor_rejects_a_closed_unknown_name_but_not_dynamic_selection() {
    use wang_core::{BufferHost, Value, Vm};

    let library = "pub class Cell { n: int32; }";
    for (name, diagnostic) in [
        ("Missing", "unknown type `Missing`"),
        ("lib.Cell", "unknown type `lib.Cell`"),
        ("m1::Cell", "unknown type `m1::Cell`"),
    ] {
        let source = format!(
            "import \"lib.wang\" as lib;\n// 中文\nfn main() {{ Reflect.New(\"{name}\"); }}"
        );
        let errors = build_sources("main.wang", &[
            ("main.wang".into(), source.clone()),
            ("lib.wang".into(), library.into()),
        ]).unwrap_err();
        let [error] = errors.as_slice() else { panic!("{errors:?}"); };
        assert_eq!(error.code.as_deref(), Some("E_REFLECT_UNKNOWN_TYPE"));
        assert_eq!(error.message, diagnostic);
        let span = error.span.unwrap();
        assert_eq!(&source[span.start as usize..span.end as usize], format!("\"{name}\""));
    }

    let project = build_sources("main.wang", &[
        ("main.wang".into(), r#"
            import "lib.wang" as lib;
            fn selected(name: string) -> bool {
                return Reflect.IsType(Reflect.New(name), "Cell");
            }
            fn main() {
                let explicit = new lib.Cell { n: 5 };
                Assert(Reflect.IsType(explicit, "Cell"));
                Assert(Reflect.IsType(Reflect.New("Cell"), "Cell"));
                Assert(Reflect.Kind("Missing") == "");
            }
        "#.into()),
        ("lib.wang".into(), library.into()),
    ]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert!(matches!(
        vm.run_function(0, "selected", vec![Value::str("Cell")]),
        Ok(Value::Bool(true))
    ));
    let errors = vm.run_function(0, "selected", vec![Value::str("Missing")]).unwrap_err();
    assert!(errors[0].message.contains("unknown type `Missing`"), "{errors:?}");
}
