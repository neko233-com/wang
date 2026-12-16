//! Checker-only coverage of the ordinary nominal dynamic-call contract.
use std::sync::Arc;
use wang_core::{driver::build_sources, CheckedProject, Diagnostic};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn rejects(source: &str, code: &str) {
    let ds = check(source).unwrap_err();
    assert!(ds.iter().any(|d| d.code.as_deref() == Some(code)), "{source}\n{ds:?}");
}

#[test]
fn interface_requires_exact_result_and_argument_types_without_wildcards() {
    for (required, actual) in [
        ("fn sample(input: int32) -> int32;", "fn sample(value: int32) -> any { return \"not an int\"; }"),
        ("fn sample(input: any) -> int32;", "fn sample(value: int32) -> int32 { return value; }"),
        ("fn sample(input: int32) -> int32;", "fn sample(value: any) -> int32 { return 1; }"),
        ("fn sample(input: int32) -> int32;", "fn sample(value: int64) -> int32 { return 1; }"),
        ("fn sample(input: int32) -> int32;", "fn sample() -> int32 { return 1; }"),
    ] {
        rejects(&format!("interface Reader {{ {required} }} class Actual implements Reader {{ {actual} }} fn main() {{}}"),
            "E_INTERFACE_IMPL_SIGNATURE");
    }
}

#[test]
fn interface_implements_requires_concrete_sync_body_and_declaration_mode() {
    for actual in [
        "async fn sample(value: int32) -> int32 { return value; }",
        "extern fn sample(value: int32) -> int32;",
        "fn sample(value: int32) -> int32;",
        "fn sample<T>(value: int32) -> int32 { return value; }",
    ] {
        rejects(&format!("interface Reader {{ fn sample(input: int32) -> int32; }} class Actual implements Reader {{ {actual} }} fn main() {{}}"),
            "E_INTERFACE_IMPL_CALLABLE");
    }
    for (signature, code) in [
        ("async fn sample(input: int32) -> int32;", "E_INTERFACE_ASYNC_UNSUPPORTED"),
        ("fn sample<T>(input: int32) -> int32;", "E_INTERFACE_GENERIC_UNSUPPORTED"),
        ("fn sample(var input: int32) -> int32;", "E_VAR_SIGNATURE"),
        ("fn sample(take input: int32) -> int32;", "E_TAKE_SIGNATURE"),
    ] {
        rejects(&format!("interface Reader {{ {signature} }} fn main() {{}}"), code);
    }
}

#[test]
fn interface_preserves_imports_exact_any_and_readonly_ordinary_calls() {
    let files = [
        ("contract.wang".into(), r#"
            pub interface Reader {
                fn sample(input: int32) -> int32;
                fn echo(input: any) -> any;
                fn head(input: ReadOnlyList<int32>) -> int32;
            }
        "#.into()),
        ("main.wang".into(), r#"
            import "contract.wang" as contract;
            class Local implements contract.Reader {
                fn sample(other: int32) -> int32 { return other; }
                fn echo(other: any) -> any { return other; }
                fn head(other: ReadOnlyList<int32>) -> int32 { return other[0]; }
            }
            fn probe(reader: contract.Reader, seq: ReadOnlyList<int32>) -> int32 {
                let raw: any = reader.echo("text");
                let x: int32 = reader.sample(4);
                return x + reader.head(seq);
            }
            fn main() { let reader: contract.Reader = new Local {}; }
        "#.into()),
    ];
    build_sources("main.wang", &files).expect("exact imported interface methods must still check");
    check(r#"
        class Holder<T> {
            readonly value: T;
            fn get() -> T { return self.value; }
        }
        fn main() { let h = new Holder { value: 4 }; let x: int32 = h.get(); }
    "#).expect("direct generic enclosing class is unrelated to interface dispatch");
}
