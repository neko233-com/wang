use wang_core::driver::build_sources;

#[test]
fn erased_channel_destinations_fail_with_the_original_operand_span() {
    for (line, marked) in [
        (
            "fn restore(value: any) -> Channel<bool> { return value as Channel<bool>; }",
            "value",
        ),
        (
            "fn restore(value: any) -> Channel<any> { return value as Channel<any>; }",
            "value",
        ),
        (
            "fn restore(value: any) -> [Channel<bool>] { return value as [Channel<bool>]; }",
            "value",
        ),
        (
            "fn restore<T>(value: T) -> Channel<bool> { return value as Channel<bool>; }",
            "value",
        ),
        (
            "fn restore<T>(value: T) -> Channel<bool> { return value; }",
            "value",
        ),
        (
            "fn restore(value: any) -> Channel<bool> { return value; }",
            "value",
        ),
        (
            "fn restore(value: Arc<any>) -> Arc<Channel<bool>> { return value; }",
            "value",
        ),
        (
            "fn restore<T>(values: [T]) -> ReadOnlyList<Channel<bool>> { return values; }",
            "values",
        ),
    ] {
        // The invalid function is never called and does not access channel data.
        let source = format!("// 日本語\n{line}\nfn main() {{}}");
        let diagnostics =
            build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
        let [error] = diagnostics.as_slice() else {
            panic!("expected a single checked diagnostic for {line}: {diagnostics:?}");
        };
        assert_eq!(error.code.as_deref(), Some("E_CHANNEL_ERASURE"));
        assert!(
            error.message.contains("keep its original typed handle"),
            "{error:?}"
        );
        let span = error.span.unwrap();
        assert_eq!(
            &source[span.start as usize..span.end as usize],
            marked,
            "{line}"
        );
    }
}

#[test]
fn preserving_a_nominal_payload_keeps_its_checked_channel_type() {
    let source = r#"
import "left.wang" as left;
fn relay(input: Channel<left.Mode>) -> Channel<left.Mode> {
    return input as Channel<left.Mode>;
}
fn main() {
    let input: Channel<left.Mode> = Channel.Create(1);
    let opaque: any = relay(input) as any;
}
"#;
    let nominal = "pub enum Mode { Ready = 7, }";
    build_sources(
        "main.wang",
        &[
            ("main.wang".into(), source.into()),
            ("left.wang".into(), nominal.into()),
        ],
    )
    .unwrap();

    let bad = r#"
import "left.wang" as left;
import "right.wang" as right;
fn unrelated(value: Channel<left.Mode>) -> Channel<right.Mode> {
    return value as Channel<right.Mode>;
}
fn main() {}
"#;
    let diagnostics = build_sources(
        "main.wang",
        &[
            ("main.wang".into(), bad.into()),
            ("left.wang".into(), nominal.into()),
            ("right.wang".into(), nominal.into()),
        ],
    )
    .unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|error| error.message.contains("cannot cast")),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics
            .iter()
            .all(|error| error.code.as_deref() != Some("E_CHANNEL_ERASURE")),
        "{diagnostics:?}"
    );
}
