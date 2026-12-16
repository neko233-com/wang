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
fn opaque(n: any) -> any { return n; }
fn check_scalar(n: any, joined: bool, replacement: int32) {
    Io.Println("callee");
    Assert(joined);
    AssertEq(n, n);
    AssertEq(replacement, 90);
}
async fn step() -> bool { return true; }

async fn raw_bind(t: Task) -> int32 {
    let bytes = b"ABC";
    let result = finish(bytes, make_packet(bytes, true), await observed(t).Join(), suffix(), true);
    return result;
}
async fn copy_return(t: Task) -> int32 {
    let bytes = b"ABC";
    return finish(bytes, make_packet(bytes, false), await Task.Join(observed(t)), suffix(), false);
}
async fn scalar_evaluate(t: Task) {
    check_scalar(opaque(42 as int32), await observed(t).Await(), suffix());
}
async fn same_stack() -> int32 {
    let bytes = b"ABC";
    return finish(bytes, make_packet(bytes, true), await step(), suffix(), true);
}
fn main() {}
"#;

#[test]
fn checked_direct_join_admits_the_actual_pending_arguments_before_waiting() {
    let project = build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();

    // The only raw carrier is an actual evaluated argument, not a lexical
    // value reachable from raw_bind. Retire the actual timer on every route
    // before making assertions, even when the attempt never waits.
    let task = vm.run_function(0, "deadline", vec![]).unwrap();
    let denied = vm.run_function(0, "raw_bind", vec![task.clone()]);
    let retired = vm.run_function(0, "retire", vec![task]);
    assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
    let diagnostics = denied.expect_err("the argument holding a raw view cannot cross Join");
    let [diagnostic] = diagnostics.as_slice() else { panic!("{diagnostics:?}") };
    assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"));
    let span = diagnostic.span.unwrap();
    assert_eq!(&SOURCE[span.start as usize..span.end as usize], "await observed(t).Join()");
    assert_eq!(vm.host().take_out(), "prefix\noperand\n");

    let task = vm.run_function(0, "deadline", vec![]).unwrap();
    let copied = vm.run_function(0, "copy_return", vec![task.clone()]);
    let retired = vm.run_function(0, "retire", vec![task]);
    assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
    assert!(matches!(copied, Ok(Value::Int(66))), "{copied:?}");
    assert_eq!(vm.host().take_out(), "prefix\noperand\nsuffix\ncallee\n");

    let task = vm.run_function(0, "deadline", vec![]).unwrap();
    let scalar = vm.run_function(0, "scalar_evaluate", vec![task.clone()]);
    let retired = vm.run_function(0, "retire", vec![task]);
    assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
    assert!(matches!(scalar, Ok(Value::Void)), "{scalar:?}");
    assert_eq!(vm.host().take_out(), "operand\nsuffix\ncallee\n");

    let synchronous = vm.run_function(0, "same_stack", vec![]);
    assert!(matches!(synchronous, Ok(Value::Int(90))), "{synchronous:?}");
    assert_eq!(vm.host().take_out(), "prefix\nsuffix\ncallee\n");
}
