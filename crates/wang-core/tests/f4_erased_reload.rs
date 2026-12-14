use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Value, Vm};

fn checked(text: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap()
}

#[test]
fn failed_candidate_cannot_mutate_an_erased_hot_buffer() {
    let old = checked(
        r#"
hot var state: any = b"abc";
hot var doc: any = Json.Parse("[7]");
fn main() {
    let buf = state as bytes;
    Io.Println(buf.Get(0));
    let j = doc as json;
    Io.Println(j.Get("0").AsI64());
}
"#,
    );
    let candidate = checked(
        r#"
hot var state: any = b"xyz";
hot var doc: any = Json.Parse("[8]");
fn initialize() -> int {
    let buf = state as bytes;
    buf.Set(0, 120);
    let j = doc as json;
    j.Set("0", Json.FromI64(17));
    Panic("candidate injected failure");
    return 0;
}
var invoke: int = initialize();
fn main() {}
"#,
    );
    let mut vm = Vm::new(BufferHost::new());
    vm.load(old.clone(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "97\n7\n");
    let errors = vm.load(candidate, true).unwrap_err();
    assert!(errors[0].message.contains("candidate injected failure"));
    assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
    assert_eq!(vm.reload_count, 0);
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "97\n7\n");
}

#[test]
fn successful_snapshot_keeps_typed_and_nested_erased_aliases_coherent() {
    let text = r##"
class Envelope { buffer: any; document: any; }
hot var buffer: bytes = b"abc";
hot var document: json = Json.Parse(r#"{"code":7}"#);
hot var wrapper: Envelope = new Envelope { buffer: buffer, document: document };
hot var another_buffer: any = buffer;
hot var another_document: any = document;
hot var inline: any = 9;
fn main() {
    AssertEq(buffer.Get(0), 97);
    AssertEq(document.Get("code").AsI64(), 7);
    let nested_buffer = wrapper.buffer as bytes;
    nested_buffer.Set(0, 120);
    let erased_buffer = another_buffer as bytes;
    Io.Println(buffer.Get(0));
    Io.Println(erased_buffer.Get(0));
    let nested_doc = wrapper.document as json;
    nested_doc.Set("code", Json.FromI64(41));
    let erased_doc = another_document as json;
    Io.Println(document.Get("code").AsI64());
    Io.Println(erased_doc.Get("code").AsI64());
    Io.Println(inline as int);
}
"##;
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(text), false).unwrap();
    let Value::Bytes(old_bytes) = vm.globals()["m0::buffer"].clone() else {
        panic!("typed bytes");
    };
    let Value::Json(old_doc) = vm.globals()["m0::document"].clone() else {
        panic!("typed JSON");
    };
    let new = checked(
        &text
            .replace("b\"abc\"", "b\"zzz\"")
            .replace("hot var inline: any = 9;", "hot var inline: any = 20;"),
    );
    vm.load(new.clone(), true).unwrap();
    assert_eq!(vm.reload_count, 1);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &new));
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "120\n120\n41\n41\n9\n");
    assert_eq!(&*old_bytes.borrow(), b"abc");
    assert_eq!(old_doc.borrow()["code"].as_i64(), Some(7));
}

#[test]
fn unknown_erased_nested_state_is_rejected_before_initializer_runs() {
    let old = checked(
        r#"
class Room { number: int; }
class Envelope { inner: any; }
hot var wrapper: Envelope = new Envelope { inner: new Room { number: 7 } };
fn main() {
    let room = wrapper.inner as Room;
    Io.Println(room.number);
}
"#,
    );
    let candidate = checked(
        r#"
class Room { number: int; }
class Envelope { inner: any; }
hot var wrapper: Envelope = new Envelope { inner: new Room { number: 21 } };
fn initialize() -> int {
    Io.Println("candidate side effect");
    return 21;
}
var rejected: int = initialize();
fn main() { Panic("candidate should not serve"); }
"#,
    );
    let mut vm = Vm::new(BufferHost::new());
    vm.load(old.clone(), false).unwrap();
    let errors = vm.load(candidate, true).unwrap_err();
    assert_eq!(errors[0].code.as_deref(), Some("E_HOT_SCHEMA_INCOMPATIBLE"));
    assert!(errors[0].message.contains("`wrapper.inner`"), "{errors:?}");
    assert!(
        errors[0].message.contains("cannot isolate erased hot"),
        "{errors:?}"
    );
    assert!(
        vm.host().take_out().is_empty(),
        "candidate initializer must not run"
    );
    assert_eq!(vm.reload_count, 0);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "7\n");
}
