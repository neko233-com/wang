#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::{cell::RefCell, rc::Rc};
use wang_core::{driver::build_sources, BufferHost, Host, Value, Vm};

const SOURCE: &str = r#"
extern fn predicted_raw() -> bool;
extern fn predicted_int() -> bool;

class Packet { data: any; }

fn deadline() -> Task { return Task.AfterMs(15); }
fn retire(t: Task) -> bool { return t.Join(); }
fn operand(t: Task) -> Task {
    Io.Println("operand");
    return t;
}
fn observed(t: Task, packet: Packet, bytes: byte[], raw: bool) -> Task {
    Io.Println("operand");
    if (raw) {
        packet.data = bytes.View().Sub(1, 2);
    } else {
        packet.data = bytes.Slice(1, 2);
    }
    return t;
}
fn mark(flag: bool) -> bool {
    Io.Println("mark");
    return flag;
}
async fn alias_at_join(t: Task) -> int32 {
    let bytes = b"ABC";
    let retained = new Packet { data: 0 };
    if (!(mark(false) == await observed(t, retained, bytes, true).Join())) {
        Io.Println("body");
    }
    return 7;
}
async fn pending_host_raw(t: Task) -> int32 {
    if (predicted_raw() == (predicted_int() != await operand(t).Join())) {
        Io.Println("body");
    }
    return 7;
}
async fn safe_eager(t: Task) -> int32 {
    let bytes = b"ABC";
    let retained = new Packet { data: 0 };
    if (!(await Task.Join(observed(t, retained, bytes, false)) != mark(true))) {
        Io.Println("body");
    }
    bytes.Set(1, 90);
    let copied = retained.data as byte[];
    return copied.Get(0);
}
async fn skipped_wrapper(t: Task) -> int32 {
    if (mark(true) || !(predicted_raw() != await operand(t).Join())) {
        Io.Println("body");
    }
    return 8;
}
async fn safe_host_legacy(t: Task) -> int32 {
    if (predicted_int() != await operand(t).Join()) {
        Io.Println("body");
        return 9;
    }
    return 7;
}
fn main() {}
"#;

struct FixtureHost(BufferHost);

impl Host for FixtureHost {
    fn print(&mut self, text: &str) { self.0.print(text); }
    fn eprint(&mut self, text: &str) { self.0.eprint(text); }
    fn now_ms(&mut self) -> i64 { self.0.now_ms() }

    // This is a local Rust Host implementation, not DLL/FFI. The legacy
    // default path intentionally does not enforce a declared result tag.
    fn call_extern(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        if !args.is_empty() {
            return Err("unexpected argument".into());
        }
        match name {
            "predicted_raw" => {
                self.print("raw-host\n");
                Ok(Value::memview(Rc::new(RefCell::new(vec![42])), 0, 1))
            }
            "predicted_int" => {
                self.print("int-host\n");
                Ok(Value::Int(7))
            }
            _ => Err(format!("unexpected local callback {name}")),
        }
    }
}

#[test]
fn checked_boolean_continuations_guard_actual_eager_operands_before_join() {
    let project = build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let mut vm = Vm::new(FixtureHost(BufferHost::new()));
    vm.load(project, false).unwrap();

    for (entry, expected_span, stdout) in [
        ("alias_at_join", "await observed(t, retained, bytes, true).Join()", "mark\noperand\n"),
        ("pending_host_raw", "await operand(t).Join()", "raw-host\nint-host\noperand\n"),
    ] {
        let task = vm.run_function(0, "deadline", vec![]).unwrap();
        let denied = vm.run_function(0, entry, vec![task.clone()]);
        let retired = vm.run_function(0, "retire", vec![task]);
        assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
        let diagnostics = denied.expect_err("the real Join must inspect all retained actual values");
        let [diagnostic] = diagnostics.as_slice() else { panic!("{diagnostics:?}") };
        assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"), "{diagnostics:?}");
        let span = diagnostic.span.unwrap();
        assert_eq!(&SOURCE[span.start as usize..span.end as usize], expected_span);
        assert_eq!(vm.host().0.take_out(), stdout);
    }

    for (entry, expected, stdout) in [
        ("safe_eager", 66, "operand\nmark\nbody\n"),
        ("skipped_wrapper", 8, "mark\nbody\n"),
        ("safe_host_legacy", 9, "int-host\noperand\nbody\n"),
    ] {
        let task = vm.run_function(0, "deadline", vec![]).unwrap();
        let result = vm.run_function(0, entry, vec![task.clone()]);
        let retired = vm.run_function(0, "retire", vec![task]);
        assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
        assert!(matches!(&result, Ok(Value::Int(value)) if *value == expected), "{result:?}");
        assert_eq!(vm.host().0.take_out(), stdout);
    }
}
