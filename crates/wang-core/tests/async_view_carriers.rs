//! Compile-time policy only. Never load, construct or execute a refused value.
use std::sync::Arc;
use wang_core::{driver::build_sources, CheckedProject, Diagnostic};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn expect_spans(errors: &[Diagnostic], expected: &[&str]) {
    let mut actual = Vec::new();
    for d in errors {
        assert_eq!(d.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
        let file = d.file.as_ref().unwrap();
        assert!(file.path.ends_with("main.wang"), "{errors:?}");
        let span = d.span.unwrap();
        actual.push(&file.text[span.start as usize..span.end as usize]);
    }
    assert_eq!(actual.as_slice(), expected);
}

#[test]
fn carriers_follow_structural_values_but_not_sync_signatures() {
    for (shape, token) in [
        ("[memview]", "[memview]"),
        ("List<memview>", "List"),
        ("ReadOnlyList<memview>", "ReadOnlyList"),
        ("Queue<memview>", "Queue"),
        ("Set<memview>", "Set"),
        ("ReadOnlySet<memview>", "ReadOnlySet"),
        ("Map<memview, int32>", "Map"),
        ("Map<int32, List<memview>>", "Map"),
        ("ReadOnlyMap<memview, int32>", "ReadOnlyMap"),
        ("ReadOnlyMap<int32, [memview]>", "ReadOnlyMap"),
        ("Channel<memview>", "Channel"),
        ("Rc<memview>", "Rc"),
        ("Arc<memview>", "Arc"),
        ("Weak<memview>", "Weak"),
        ("ArenaRef<memview>", "ArenaRef"),
    ] {
        let source = format!("fn inspect(input: {shape}) {{}} fn main() {{}}");
        check(&source).unwrap_or_else(|errors| panic!("{shape}: {errors:?}"));
        expect_spans(&check(&format!("async {source}")).unwrap_err(), &[token]);
    }
}

#[test]
fn carriers_propagate_back_through_a_forward_cycle_only_with_a_seed() {
    let source = "async fn inspect(input: Packet) {}
        class Packet { edges: List<Link>; }
        class Link { parent: Packet; tail: Leaf; }
        class Leaf { data: byte[]; }
        fn main() {}";
    check(source).unwrap();
    let marked = source.replace("data: byte[]", "data: memview");
    expect_spans(&check(&marked).unwrap_err(), &["Packet"]);
    check(&marked.replace("async fn", "fn")).unwrap();
}

#[test]
fn carriers_do_not_cross_same_named_imports() {
    let main = r#"import "buffer.wang" as copied;
        import "window.wang" as borrowed;
        async fn inspect(input: copied.Packet) {}
        fn main() {}"#;
    let sources = |entry: &str| {
        build_sources(
            "main.wang",
            &[
                ("main.wang".into(), entry.into()),
                ("buffer.wang".into(), "pub class Packet { data: byte[]; }".into()),
                ("window.wang".into(), "pub class Packet { data: memview; }".into()),
            ],
        )
    };
    sources(main).unwrap();
    // Named type spans start at the qualifier, even on an imported type.
    let changed = main.replace("copied.Packet", "borrowed.Packet");
    expect_spans(&sources(&changed).unwrap_err(), &["borrowed"]);
}

#[test]
fn carriers_include_the_implicit_receiver_even_without_a_field_read() {
    let source = "class Holder {
            entries: Queue<Entry>;
            async fn Noop() {}
        }
        class Entry { data: memview; }
        fn main() {}";
    expect_spans(&check(source).unwrap_err(), &["fn Noop()"]);
    check(&source.replace("async fn", "fn")).unwrap();
    check(&source.replace("memview", "byte[]")).unwrap();
}

#[test]
fn carriers_check_context_and_producer_before_erasure() {
    let prefix = "class Packet { data: memview; }
        fn rows() -> List<Packet> { return List.New(); }
        fn main() {}";
    for (body, token) in [
        ("let items: List<Packet> = List.New();", "List.New()"),
        ("let opaque: any = rows();", "rows()"),
        ("let saved = input as Packet;", "input as Packet"),
        // A named type contributes its first token to the parser's cast span.
        ("let saved = input as List<Packet>;", "input as List"),
    ] {
        let src = format!("{prefix} async fn inspect(input: any) {{ {body} }}");
        expect_spans(&check(&src).unwrap_err(), &[token]);
    }
    let result = format!("{prefix} async fn load() -> List<Packet> {{ return rows(); }}");
    expect_spans(&check(&result).unwrap_err(), &["List", "rows()"]);
}

#[test]
fn carriers_do_not_treat_function_types_or_unrelated_data_as_payloads() {
    check(
        "fn inspect(v: memview) -> int32 { return v.Len(); }
         interface Reader { fn Get() -> int32; }
         class Packet { data: List<byte[]>; }
         async fn keep(input: any, reader: Reader, snapshot: Packet) {
             let callback = inspect;
             let opaque: any = snapshot;
         }
         fn main() {}",
    )
    .unwrap();
}
