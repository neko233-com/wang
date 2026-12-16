#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use wang_core::{driver::build_sources, BufferHost, Value, Vm};

const SOURCE: &str = r#"
class Packet { data: any; }
class Parcel { nested: any; }

fn deadline() -> Task { return Task.AfterMs(15); }
fn finish(t: Task) -> bool { return t.Join(); }
fn fill(outer: Parcel, bytes: byte[], raw: bool) {
    let alias = outer.nested as Packet;
    if (raw) {
        alias.data = bytes.View().Sub(1, 2);
    } else {
        alias.data = bytes.Slice(1, 2);
    }
}
fn task_operand(t: Task, outer: Parcel, bytes: byte[], raw: bool) -> Task {
    fill(outer, bytes, raw);
    return t;
}
fn sample(outer: Parcel, raw: bool) -> int32 {
    let nested = outer.nested as Packet;
    if (raw) {
        let window = nested.data as memview;
        return window.Get(0);
    }
    let copied = nested.data as byte[];
    return copied.Get(0);
}
async fn guard(t: Task, raw: bool) -> int32 {
    let bytes = b"ABC";
    let package = new Parcel { nested: new Packet { data: 0 } };
    let kept: any = 7 as int32;
    let ready: bool = await task_operand(t, package, bytes, raw).Join();
    Assert(ready);
    bytes.Set(1, 90);
    AssertEq(kept, kept);
    Io.Println("after ordinary Join");
    return sample(package, raw);
}
async fn standalone(t: Task, opaque: any) -> int32 {
    await Task.Join(t);
    AssertEq(opaque, opaque);
    return 7;
}
async fn step(n: int32) -> int32 { return n + 1; }
async fn same_stack() -> int32 {
    let bytes = b"ABC";
    let package = new Parcel { nested: new Packet { data: 0 } };
    fill(package, bytes, true);
    let advance = await step(1);
    bytes.Set(1, 90);
    return sample(package, true) + advance;
}
fn main() {}
"#;

#[test]
fn checked_join_rejects_nested_alias_mutation_but_accepts_copies_and_sync_awaits() {
    let program = build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();

    // Use an actual ordinary timer; retain and join it even on a negative
    // route that does not register the attempted await.
    let task = vm.run_function(0, "deadline", vec![]).unwrap();
    let denied = vm.run_function(0, "guard", vec![task.clone(), Value::Bool(true)]);
    let retired = vm.run_function(0, "finish", vec![task.clone()]);
    assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
    let diagnostics = denied.expect_err("the actual alias mutation reaches a raw view");
    let [d] = diagnostics.as_slice() else { panic!("{diagnostics:?}") };
    assert_eq!(d.code.as_deref(), Some("E_VIEW_ASYNC"), "{diagnostics:?}");
    let span = d.span.unwrap();
    assert_eq!(&SOURCE[span.start as usize..span.end as usize],
        "await task_operand(t, package, bytes, raw).Join()");
    assert!(vm.host().take_out().is_empty());

    let task = vm.run_function(0, "deadline", vec![]).unwrap();
    let copied = vm.run_function(0, "guard", vec![task.clone(), Value::Bool(false)]);
    let standalone = vm.run_function(0, "standalone", vec![task.clone(), Value::Int(7)]);
    let retired = vm.run_function(0, "finish", vec![task]);
    assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
    assert!(matches!(copied, Ok(Value::Int(66))), "{copied:?}");
    assert!(matches!(standalone, Ok(Value::Int(7))), "{standalone:?}");
    assert_eq!(vm.host().take_out(), "after ordinary Join\n");

    let synchronous = vm.run_function(0, "same_stack", vec![]);
    assert!(matches!(synchronous, Ok(Value::Int(92))), "{synchronous:?}");
}
