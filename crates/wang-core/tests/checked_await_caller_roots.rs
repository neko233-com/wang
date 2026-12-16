#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use wang_core::{driver::build_sources, BufferHost, Value, Vm};

const SOURCE: &str = r#"
class Packet { data: any; }
class Parcel { nested: any; }

fn deadline() -> Task { return Task.AfterMs(15); }
fn retire(t: Task) -> bool { return t.Join(); }
fn make_packet(bytes: byte[], raw: bool) -> Parcel {
    Io.Println("prefix");
    let packet = new Packet { data: 0 };
    let parcel = new Parcel { nested: packet };
    if (raw) {
        packet.data = bytes.View().Sub(1, 2);
    } else {
        packet.data = bytes.Slice(1, 2);
    }
    return parcel;
}
fn observed(t: Task) -> Task {
    Io.Println("operand");
    return t;
}
fn change_caller_alias(t: Task, parcel: Parcel, bytes: byte[]) -> Task {
    Io.Println("operand");
    let packet = parcel.nested as Packet;
    packet.data = bytes.View().Sub(1, 2);
    return t;
}
fn suffix() -> int32 {
    Io.Println("suffix");
    return 90;
}
fn finish(bytes: byte[], parcel: Parcel, joined: bool, replacement: int32, raw: bool) -> int32 {
    Io.Println("callee");
    Assert(joined);
    AssertEq(replacement, 90);
    bytes.Set(1, 90);
    let packet = parcel.nested as Packet;
    if (raw) {
        let window = packet.data as memview;
        return window.Get(0);
    }
    let copy = packet.data as byte[];
    return copy.Get(0);
}
fn scalar(opaque: any, joined: bool, replacement: int32) {
    Io.Println("callee");
    AssertEq(opaque, opaque);
    Assert(joined);
    AssertEq(replacement, 90);
}
async fn bridge(t: Task) -> bool {
    let done = await t.Join();
    return done;
}
async fn pure(t: Task) -> bool { return true; }

async fn transient_prefix(t: Task) -> int32 {
    let bytes = b"ABC";
    let result = finish(bytes, make_packet(bytes, true), await bridge(observed(t)), suffix(), true);
    return result;
}
async fn changed_lexical(t: Task) {
    let bytes = b"ABC";
    let retained = make_packet(bytes, false);
    scalar(7 as int32, await bridge(change_caller_alias(t, retained, bytes)), suffix());
}
async fn copied_return(t: Task) -> int32 {
    let bytes = b"ABC";
    return finish(bytes, make_packet(bytes, false), await bridge(observed(t)), suffix(), false);
}
async fn pure_same_stack(t: Task) -> int32 {
    let bytes = b"ABC";
    return finish(bytes, make_packet(bytes, true), await pure(observed(t)), suffix(), true);
}
fn main() {}
"#;

#[test]
fn checked_await_bridge_admits_actual_caller_roots_before_the_child_join() {
    let project = build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();

    // Both failing caller frames have a view that the child frame cannot
    // independently see: one solely in a pending argument, one in a caller
    // lexical object written by the bridge call's Task operand.
    for entry in ["transient_prefix", "changed_lexical"] {
        let task = vm.run_function(0, "deadline", vec![]).unwrap();
        let denied = vm.run_function(0, entry, vec![task.clone()]);
        let retired = vm.run_function(0, "retire", vec![task]);
        assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
        let diagnostics = denied.expect_err("the real child Join cannot keep a caller's raw view live");
        let [diagnostic] = diagnostics.as_slice() else { panic!("{diagnostics:?}") };
        assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"), "{diagnostics:?}");
        let span = diagnostic.span.unwrap();
        assert_eq!(&SOURCE[span.start as usize..span.end as usize], "await t.Join()");
        assert_eq!(vm.host().take_out(), "prefix\noperand\n");
    }

    for (entry, expected) in [("copied_return", 66), ("pure_same_stack", 90)] {
        let task = vm.run_function(0, "deadline", vec![]).unwrap();
        let result = vm.run_function(0, entry, vec![task.clone()]);
        let retired = vm.run_function(0, "retire", vec![task]);
        assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
        assert!(matches!(&result, Ok(Value::Int(value)) if *value == expected), "{result:?}");
        assert_eq!(vm.host().take_out(), "prefix\noperand\nsuffix\ncallee\n");
    }
}
