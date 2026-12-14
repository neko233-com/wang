use wang_core::driver::build_sources;
use wang_core::reflection::{DefaultConstructor, FieldDefault};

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
fn reflection_chooses_the_same_checked_identity_as_the_metadata_table() {
    let project = build_sources(
        "main.wang",
        &[
            (
                "main.wang".into(),
                r#"import "b.wang" as b; import "a.wang" as a; fn main() { Reflect.New("Cell"); }"#
                    .into(),
            ),
            ("a.wang".into(), "pub class Cell { a: int32; }".into()),
            ("b.wang".into(), "pub class Cell { b: int32; }".into()),
        ],
    )
    .unwrap();
    let metadata = project
        .reflection
        .types
        .iter()
        .find(|ty| ty.name == "Cell")
        .unwrap();
    let plan = DefaultConstructor::resolve("Cell", project.structs.values()).unwrap();
    assert_eq!(metadata.key, plan.definition().key);
    assert_eq!(plan.fields().count(), 1);
}
