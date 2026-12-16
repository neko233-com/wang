use wang_core::{driver::build_sources, BufferHost, Vm};

#[test]
fn direct_erased_array_literal_rejects_only_the_proven_raw_element() {
    const BODY: &str = r#"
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
    let source = |payload: &str, read_type: &str| {
        format!(
            "{BODY}\n\
            fn payload(b: byte[]) -> any {{ return {payload}; }}\n\
            fn offer(b: byte[]) -> [any] {{ return [0 as int32, forward(payload(b))]; }}\n\
            fn sample(p: [any]) -> int32 {{\n\
                let value = p[1] as {read_type};\n\
                return value.Get(0);\n\
            }}\n"
        )
    };
    let checked = |text: String| build_sources("main.wang", &[("main.wang".into(), text)]);

    // Compile only: the raw candidate is never loaded or executed.
    let errors = checked(source("b.View().Sub(1, 2)", "memview"))
        .expect_err("the array contains a known raw view");
    let [diagnostic] = errors.as_slice() else { panic!("{errors:?}") };
    assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
    assert!(diagnostic.message.contains("array with an erased memview"), "{errors:?}");
    let file = diagnostic.file.as_ref().unwrap();
    let span = diagnostic.span.expect("locate the array-producing call");
    assert_eq!(&file.text[span.start as usize..span.end as usize], "offer(b)");

    // The same literal shape can carry an inert number plus an owned byte
    // copy. The later source change does not alter the copied byte.
    let copy = checked(source("b.Slice(1, 2)", "byte[]")).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(copy, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "68\n");
}
