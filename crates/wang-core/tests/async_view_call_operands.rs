//! Static admission only; rejected inputs never construct a runtime value.
use wang_core::driver::build_sources;

const HELPER: &str = r#"
async fn step() -> int32 { return 1; }
async fn accept(value: any) -> int32 { return await step(); }
async fn accept_array(value: [any]) -> int32 { return await step(); }
async fn accept_packet(value: Packet) -> int32 { return await step(); }
async fn unit(value: any) {}
fn identity(value: any) -> any { return value; }
fn erase(bytes: byte[]) -> any { return bytes.View(); }
class Observer {
    ready: bool;
    async fn Take(value: any) -> int32 { return await step(); }
}
class Packet {
    data: any;
    readonly stamp: int32;
    async fn Hold() -> int32 { return await step(); }
}
"#;

fn check(body: &str, position: Option<&str>) {
    let text = format!("{HELPER}\nfn main() {{ let b = b\"x\"; {body} }}");
    let files = [("main.wang".into(), text)];
    let checked = build_sources("main.wang", &files);
    let Some(position) = position else {
        checked.unwrap();
        return;
    };
    let errors = checked.unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    let error = &errors[0];
    assert_eq!(error.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
    let span = error.span.unwrap();
    let file = error.file.as_ref().unwrap();
    assert_eq!(&file.text[span.start as usize..span.end as usize], position);
}

#[test]
fn resolved_async_calls_reject_direct_and_aliased_raw_operands_before_erasure() {
    for (body, position) in [
        ("let n = accept(b.View());", "b.View()"),
        ("let n = accept_array([0, b.View()]);", "[0, b.View()]"),
        ("let raw: any = b.View(); let alias: any = raw; let n = accept(alias);", "alias"),
        ("let source: any = erase(b); let n = accept(identity(source));", "identity(source)"),
        ("let o = new Observer { ready: true }; let n = o.Take(b.View() as any);", "b.View() as any"),
        ("wang func unit(b.View());", "b.View()"),
        ("let n = accept_packet(new Packet { stamp: -7, data: b.View() });",
            "new Packet { stamp: -7, data: b.View() }"),
        ("let n = new Packet { stamp: -7, data: b.View() }.Hold();",
            "new Packet { stamp: -7, data: b.View() }"),
    ] {
        check(body, Some(position));
    }

    let source = r#"
import "other.wang" as remote;
fn main() { let b = b"x"; let n = remote.Accept(b.View()); }
"#;
    let remote = "pub async fn Accept(input: any) -> int32 { return 1; }";
    let files = [("main.wang".into(), source.into()), ("other.wang".into(), remote.into())];
    let errors = build_sources("main.wang", &files).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code.as_deref(), Some("E_VIEW_ASYNC"));
}

#[test]
fn direct_async_operands_keep_copies_shadowing_and_unknown_values() {
    for body in [
        "let stored: any = b.Slice(0, 1); let n = accept(identity(stored));",
        "let n = accept_array([0, b.Slice(0, 1)]);",
        "let n = accept_packet(new Packet { stamp: -7, data: b.Slice(0, 1) });",
        "let n = new Packet { stamp: -7, data: b.Slice(0, 1) }.Hold();",
        "let input: any = 42; let n = accept(input);",
        "let raw: any = b.View(); { let raw: any = b.Slice(0, 1); let n = accept(raw); }",
        "let items: [any] = [b.View()]; items.Set(0, b.Slice(0, 1)); let n = accept_array(items);",
        "let stored: any = b.View(); let result = identity(stored);",
    ] {
        check(body, None);
    }
}
