use wang_core::{driver::build_sources, BufferHost, Vm};

#[test]
fn literal_reflected_field_write_preserves_value_and_effect_order() {
    let source = include_str!("../../../tests/f2-reflected-field-writes.test.wang");
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(
        vm.host().take_out(),
        "checked reflected field writes passed\n"
    );
}

#[test]
fn concrete_fields_refuse_uninitialized_or_mistyped_values_and_readonly_writes() {
    let declaration = r#"
class Item { amount: int64; }
class Cart { item: Item; amount: uint8; readonly closed: bool; }
fn only_effect() {}
"#;
    for (write, site, message) in [
        (
            r#"Reflect.FieldSet(c, "amount", false)"#,
            "false",
            "expected `uint8`, found `bool`",
        ),
        (
            r#"Reflect.FieldSet(c, "amount", 256)"#,
            "256",
            "does not fit in `uint8`",
        ),
        (
            r#"Reflect.FieldSet(c, "item", only_effect())"#,
            "only_effect()",
            "found `void`",
        ),
        (
            r#"Reflect.FieldSet(c, "closed", true)"#,
            r#""closed""#,
            "field `closed` is readonly",
        ),
    ] {
        let source = format!("{declaration}\nfn main() {{ let c = new Cart {{ item: new Item {{amount: 2}}, amount: 7, closed: false }}; {write}; }}");
        let diagnostics =
            build_sources("main.wang", &[("main.wang".into(), source.clone())]).expect_err(&source);
        assert!(
            diagnostics.iter().any(|d| {
                let Some(span) = d.span else { return false };
                &source[span.start as usize..span.end as usize] == site
                    && d.message.contains(message)
            }),
            "{diagnostics:?}"
        );
    }
}

#[test]
fn a_generic_body_cannot_treat_an_unproved_value_as_an_initialized_field() {
    let source = r#"
        class Score { value: int64; }
        fn write<T>(score: Score, value: T) {
            Reflect.FieldSet(score, "value", value);
        }
    "#;
    let errors = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
    let error = errors
        .iter()
        .find(|d| d.code.as_deref() == Some("E_REFLECT_FIELD_WRITE"))
        .expect("unchecked generic write must be rejected");
    let span = error.span.unwrap();
    assert_eq!(&source[span.start as usize..span.end as usize], "value");
}

#[test]
fn same_short_name_in_a_different_module_does_not_supply_the_field_rule() {
    let project = build_sources(
        "main.wang",
        &[
            (
                "main.wang".into(),
                r#"
                import "other.wang" as foreign;
                class Same { readonly score: bool; }
                fn main() {
                    let local = new Same { score: true };
                    let other = new foreign.Same { score: 0 };
                    Assert(Reflect.FieldSet(other, "score", 42));
                    AssertEq(other.score, 42);
                    Assert(local.score);
                }
            "#
                .into(),
            ),
            (
                "other.wang".into(),
                "pub class Same { score: int64; }".into(),
            ),
        ],
    )
    .unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}
