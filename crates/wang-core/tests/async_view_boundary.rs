use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Vm};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn reject(source: &str, token: &str) {
    // Check only. Negative inputs are never loaded into an interpreter.
    let errors = checked(source).expect_err(source);
    let diagnostic = errors
        .iter()
        .find(|d| d.code.as_deref() == Some("E_VIEW_ASYNC"))
        .unwrap_or_else(|| panic!("{source}: {errors:?}"));
    let file = diagnostic.file.as_ref().unwrap();
    let span = diagnostic.span.unwrap();
    assert_eq!(&file.text[span.start as usize..span.end as usize], token);
}

#[test]
fn direct_view_signatures_fail_even_when_unused() {
    for declaration in [
        "async fn read(v: memview) -> int32 { return 0; }",
        "async fn raw(b: byte[]) -> memview { return b.View(); }",
        "class Reader { async fn read(v: memview) -> int32 { return 0; } }",
        "class Reader { async fn raw(b: byte[]) -> memview { return b.View(); } }",
    ] {
        reject(&format!("{declaration} fn main() {{}}"), "memview");
    }
}

#[test]
fn direct_view_is_rejected_before_a_suspension_or_erasure() {
    reject(
        "async fn read(input: any) -> int32 { let v: memview = input; return 0; } fn main() {}",
        "input",
    );
    for (body, token) in [
        ("let v = b.View(); let n = await step(); return v.Get(0) + n;", "b.View()"),
        ("let erased: any = b.View(); return 0;", "b.View()"),
        ("let v = raw(b); return v.Len();", "raw(b)"),
        ("return await raw(b).Len();", "raw(b)"),
        ("return b.View().Sub(0, 1).Len();", "b.View()"),
        ("if (false) { let v = b.View(); } return 0;", "b.View()"),
    ] {
        let source = format!(
            "fn raw(b: byte[]) -> memview {{ return b.View(); }}
             async fn step() -> int32 {{ return 1; }}
             async fn read(b: byte[]) -> int32 {{ {body} }} fn main() {{}}"
        );
        reject(&source, token);
    }
}

#[test]
fn a_user_method_named_view_and_a_sync_raw_parameter_are_not_suspension_sites() {
    checked(
        r#"class Counter { n: int32; fn View() -> int32 { return self.n; } }
           fn read(v: memview) -> int32 { return v.Len(); }
           fn count() -> int32 { let b = b"ABC"; return read(b.View()); }
           async fn measure() -> int32 {
               let c = new Counter { n: 7 };
               return c.View() + count();
           }
           fn main() { AssertEq(measure(), 10); }"#,
    )
    .unwrap();
}

#[test]
fn a_copy_and_a_synchronous_subview_feed_a_scalar_await() {
    let project = checked(include_str!("../../../tests/async-view-boundary.test.wang")).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "async view boundary passed\n");
}
