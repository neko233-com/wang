use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Vm};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn expect_output(source: &str, output: &str) {
    let project = checked(source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), output);
}

const BODY: &str = r#"
class Packet { readonly data: any; }

fn forward(value: any) -> any { return value; }

async fn step(n: int32) -> int32 { return n + 1; }
async fn inspect(b: byte[]) -> int32 {
    let held = offer(b);
    let increment = await step(1);
    b.Set(1, 90);
    return sample(held) + increment;
}
fn main() { Io.Println(inspect(b"ABC")); }
"#;

const RAW: &str = r#"
fn view(b: byte[]) -> any { return b.View().Sub(1, 2); }
fn offer(b: byte[]) -> Packet { return new Packet { data: forward(view(b)) }; }
fn sample(p: Packet) -> int32 { let raw = p.data as memview; return raw.Get(0); }
"#;

const COPY: &str = r#"
fn copy(b: byte[]) -> any { return b.Slice(1, 2); }
fn offer(b: byte[]) -> Packet { return new Packet { data: forward(copy(b)) }; }
fn sample(p: Packet) -> int32 { let copy = p.data as byte[]; return copy.Get(0); }
"#;

#[test]
fn readonly_constructor_carries_only_the_actual_erased_value_into_async() {
    let raw = format!("{BODY}\n{RAW}");
    let errors = checked(&raw).expect_err("the caller would retain a raw view");
    let [diagnostic] = errors.as_slice() else { panic!("{errors:?}") };
    assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
    let source = diagnostic.file.as_ref().unwrap();
    let span = diagnostic.span.expect("the class-producing call must be located");
    assert!(source.path.ends_with("main.wang"));
    assert_eq!(&source.text[span.start as usize..span.end as usize], "offer(b)");

    // Same producer, cast and field read are valid synchronously. The view
    // observes the owner change, unlike the copy in the async control.
    let synchronous = raw
        .replace("async fn inspect", "fn inspect")
        .replace("await step", "step");
    expect_output(&synchronous, "92\n");
    expect_output(&format!("{BODY}\n{COPY}"), "68\n");
}

#[test]
fn readonly_constructor_traces_only_the_exact_immutable_erased_alias() {
    let fixture = |producer: &str, read: &str| {
        format!(
            "{BODY}\n\
            fn prepare(b: byte[]) -> any {{ return {producer}; }}\n\
            fn offer(b: byte[]) -> Packet {{\n\
                let payload: any = forward(prepare(b));\n\
                return new Packet {{ data: payload }};\n\
            }}\n\
            fn sample(p: Packet) -> int32 {{ {read} }}\n"
        )
    };
    let raw = fixture("b.View().Sub(1, 2)", "let raw = p.data as memview; return raw.Get(0);");
    let errors = checked(&raw).expect_err("the exact local stores the owner's view across await");
    let [diagnostic] = errors.as_slice() else { panic!("{errors:?}") };
    assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
    let source = diagnostic.file.as_ref().unwrap();
    let span = diagnostic.span.expect("locate the readonly carrier-producing call");
    assert_eq!(&source.text[span.start as usize..span.end as usize], "offer(b)");

    let synchronous = raw.replace("async fn inspect", "fn inspect").replace("await step", "step");
    expect_output(&synchronous, "92\n");
    expect_output(
        &fixture("b.Slice(1, 2)", "let copy = p.data as byte[]; return copy.Get(0);"),
        "68\n",
    );
    expect_output(&fixture("66 as int32", "return p.data as int32;"), "68\n");
}

#[test]
fn readonly_scalar_metadata_cannot_hide_an_erased_raw_view() {
    let body = BODY.replace(
        "class Packet { readonly data: any; }",
        "class Packet { readonly data: any; readonly tag: int32; }",
    );
    // Reverse the literal's source order to prove that the selected operand
    // follows the checked name and not the Any field's declaration index.
    let raw = RAW.replace("data: forward(view(b))", "tag: 1, data: forward(view(b))");
    let copy = COPY.replace("data: forward(copy(b))", "tag: 1, data: forward(copy(b))");
    let source = format!("{body}\n{raw}");
    let errors = checked(&source).expect_err("readonly scalar metadata cannot mask the raw view");
    let [diagnostic] = errors.as_slice() else {
        panic!("{errors:?}");
    };
    assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
    let file = diagnostic.file.as_ref().unwrap();
    let span = diagnostic.span.unwrap();
    assert_eq!(&file.text[span.start as usize..span.end as usize], "offer(b)");

    let synchronous = source.replace("async fn inspect", "fn inspect").replace("await step", "step");
    expect_output(&synchronous, "92\n");
    expect_output(&format!("{body}\n{copy}"), "68\n");
}

#[test]
fn readonly_signed_neg_literal_metadata_preserves_raw_view_proof() {
    let body = BODY.replace(
        "class Packet { readonly data: any; }",
        "class Packet { readonly data: any; readonly tag: int32; }",
    );
    for tag in ["-1", "-2147483648"] {
        let raw = RAW.replace("data: forward(view(b))",
            &format!("tag: {tag}, data: forward(view(b))"));
        let copy = COPY.replace("data: forward(copy(b))",
            &format!("tag: {tag}, data: forward(copy(b))"));
        let source = format!("{body}\n{raw}");
        let errors = checked(&source).expect_err("checked signed metadata cannot mask the raw view");
        let [diagnostic] = errors.as_slice() else { panic!("{errors:?}"); };
        assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
        let file = diagnostic.file.as_ref().unwrap();
        let span = diagnostic.span.unwrap();
        assert_eq!(&file.text[span.start as usize..span.end as usize], "offer(b)");
        expect_output(&format!("{body}\n{copy}"), "68\n");
    }

    // The same raw view remains valid in the synchronous control.
    let raw = RAW.replace("data: forward(view(b))", "tag: -2147483648, data: forward(view(b))");
    let synchronous = format!("{body}\n{raw}").replace("async fn inspect", "fn inspect")
        .replace("await step", "step");
    expect_output(&synchronous, "92\n");
}

#[test]
fn fresh_mutable_erased_constructor_marks_only_the_known_raw_initializer() {
    let body = r#"
class Packet { data: any; readonly tag: int32; }

fn forward(value: any) -> any { return value; }
async fn step(n: int32) -> int32 { return n + 1; }
async fn inspect(b: byte[]) -> int32 {
    let held = offer(b);
    let increment = await step(1);
    return sample(held) + increment;
}
fn main() { Io.Println(inspect(b"ABC")); }
"#;
    let fixture = |value: &str, read: &str| {
        format!(
            "{body}\n\
            fn prepare(b: byte[]) -> any {{ return {value}; }}\n\
            fn offer(b: byte[]) -> Packet {{\n\
                return new Packet {{ tag: 1, data: forward(prepare(b)) }};\n\
            }}\n\
            fn sample(p: Packet) -> int32 {{ {read} }}\n"
        )
    };

    // Check only: no execution, erased cast back to a view, or owner mutation.
    let raw = fixture("b.View().Sub(1, 2)", "return p.tag;");
    let errors = checked(&raw).expect_err("a fresh mutable field still contains the raw view");
    let [diagnostic] = errors.as_slice() else {
        panic!("{errors:?}");
    };
    assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
    assert!(diagnostic.message.contains("constructs a mutable field"), "{errors:?}");
    let file = diagnostic.file.as_ref().unwrap();
    let span = diagnostic.span.expect("locate the carrier-producing call");
    assert_eq!(&file.text[span.start as usize..span.end as usize], "offer(b)");

    expect_output(
        &fixture("b.Slice(1, 2)", "let copy = p.data as byte[]; return copy.Get(0);"),
        "68\n",
    );
    expect_output(&fixture("66 as int32", "return p.data as int32;"), "68\n");
}
