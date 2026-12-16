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
    Io.Println("outer-operand");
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
        let view = packet.data as memview;
        return view.Get(0);
    }
    let copy = packet.data as byte[];
    return copy.Get(0);
}

async fn terminal(t: Task) -> bool {
    let joined = await Task.Join(t);
    return joined;
}
async fn inner_relay(t: Task) -> bool {
    let joined = await terminal(t);
    return joined;
}
async fn outer_relay(t: Task) -> bool {
    let joined = await inner_relay(t);
    return joined;
}

async fn pure_terminal(t: Task) -> bool { return true; }
async fn pure_relay(t: Task) -> bool {
    let result = await pure_terminal(t);
    return result;
}

async fn retained_by_oldest(t: Task, raw: bool) -> int32 {
    let bytes = b"ABC";
    return finish(bytes, make_packet(bytes, raw), await outer_relay(observed(t)), suffix(), raw);
}
async fn pure_same_stack(t: Task) -> int32 {
    let bytes = b"ABC";
    return finish(bytes, make_packet(bytes, true), await pure_relay(observed(t)), suffix(), true);
}
fn main() {}
"#;

#[test]
fn checked_join_forwarding_keeps_the_oldest_actual_roots_until_the_real_wait() {
    let project = build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();

    // The view is solely in a pending argument of the oldest frame, never
    // passed to either relay or the terminal Task-only function.
    let task = vm.run_function(0, "deadline", vec![]).unwrap();
    let denied = vm.run_function(0, "retained_by_oldest", vec![task.clone(), Value::Bool(true)]);
    let retired = vm.run_function(0, "retire", vec![task]);
    assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
    let diagnostics = denied.expect_err("the terminal Join must see the oldest pending value");
    let [diagnostic] = diagnostics.as_slice() else { panic!("{diagnostics:?}") };
    assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"), "{diagnostics:?}");
    let span = diagnostic.span.unwrap();
    assert_eq!(&SOURCE[span.start as usize..span.end as usize], "await Task.Join(t)");
    assert_eq!(vm.host().take_out(), "prefix\nouter-operand\n");

    for (entry, flag, expected) in [
        ("retained_by_oldest", Some(false), 66),
        ("pure_same_stack", None, 90),
    ] {
        let task = vm.run_function(0, "deadline", vec![]).unwrap();
        let mut args = vec![task.clone()];
        if let Some(raw) = flag {
            args.push(Value::Bool(raw));
        }
        let result = vm.run_function(0, entry, args);
        let retired = vm.run_function(0, "retire", vec![task]);
        assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
        assert!(matches!(&result, Ok(Value::Int(value)) if *value == expected), "{result:?}");
        assert_eq!(vm.host().take_out(), "prefix\nouter-operand\nsuffix\ncallee\n");
    }
}
