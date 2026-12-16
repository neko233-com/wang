#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use wang_core::{driver::build_sources, BufferHost, Value, Vm};

const SOURCE: &str = r#"
class Packet { data: any; }
class Parcel { nested: any; }

fn deadline() -> Task { return Task.AfterMs(15); }
fn retire(t: Task) -> bool { return t.Join(); }
fn parcel() -> Parcel { return new Parcel { nested: new Packet { data: 0 } }; }

fn store(parcel: Parcel, bytes: byte[], raw: bool) {
    let alias = parcel.nested as Packet;
    if (raw) {
        alias.data = bytes.View().Sub(1, 2);
    } else {
        alias.data = bytes.Slice(1, 2);
    }
}
fn observed(t: Task, parcel: Parcel, bytes: byte[], raw: bool) -> Task {
    Io.Println("operand");
    store(parcel, bytes, raw);
    return t;
}
fn choose(flag: bool) -> bool {
    Io.Println("prefix");
    return flag;
}
fn fallback() -> bool {
    Io.Println("fallback");
    return false;
}
fn read(parcel: Parcel, raw: bool) -> int32 {
    let alias = parcel.nested as Packet;
    if (raw) {
        let window = alias.data as memview;
        return window.Get(0);
    }
    let copied = alias.data as byte[];
    return copied.Get(0);
}
async fn step(t: Task) -> bool { return true; }

async fn and_branch(t: Task, selected: bool) -> int32 {
    let bytes = b"ABC";
    let retained = parcel();
    if ((choose(selected) && await observed(t, retained, bytes, true).Join()) || fallback()) {
        Io.Println("body");
        return 9;
    } else {
        Io.Println("else");
        return 7;
    }
}

async fn or_skips(t: Task) -> int32 {
    let bytes = b"ABC";
    let retained = parcel();
    store(retained, bytes, true);
    if (choose(true) || await observed(t, retained, bytes, true).Join()) {
        Io.Println("body");
    }
    bytes.Set(1, 90);
    return read(retained, true);
}

async fn while_copy(t: Task, raw: bool) -> int32 {
    let bytes = b"ABC";
    let retained = parcel();
    var visits: int32 = 0;
    while (choose(visits < 1) && await Task.Join(observed(t, retained, bytes, raw))) {
        Io.Println("iteration");
        visits += 1;
    }
    AssertEq(visits, 1);
    bytes.Set(1, 90);
    return read(retained, false);
}

async fn sync_condition(t: Task) -> int32 {
    let bytes = b"ABC";
    let retained = parcel();
    store(retained, bytes, true);
    if (choose(true) && await step(t)) {
        Io.Println("body");
    }
    bytes.Set(1, 90);
    return read(retained, true);
}

fn main() {}
"#;

#[test]
fn checked_short_circuit_waits_only_on_selected_branches_and_admits_current_roots() {
    let project = build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();

    for (entry, expected_span) in [
        ("and_branch", "await observed(t, retained, bytes, true).Join()"),
        ("while_copy", "await Task.Join(observed(t, retained, bytes, raw))"),
    ] {
        let task = vm.run_function(0, "deadline", vec![]).unwrap();
        let denied = vm.run_function(0, entry, vec![task.clone(), Value::Bool(true)]);
        // Own and retire the real Task even when admission refused to wait.
        let retired = vm.run_function(0, "retire", vec![task]);
        assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
        let diagnostics = denied.expect_err("selected Join must check the updated lexical alias");
        let [diagnostic] = diagnostics.as_slice() else { panic!("{diagnostics:?}") };
        assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"), "{diagnostics:?}");
        let span = diagnostic.span.unwrap();
        assert_eq!(&SOURCE[span.start as usize..span.end as usize], expected_span);
        assert_eq!(vm.host().take_out(), "prefix\noperand\n");
    }

    for (entry, flag, expected, stdout) in [
        ("and_branch", Some(false), 7, "prefix\nfallback\nelse\n"),
        ("or_skips", None, 90, "prefix\nbody\n"),
        ("while_copy", Some(false), 66, "prefix\noperand\niteration\nprefix\n"),
        ("sync_condition", None, 90, "prefix\nbody\n"),
    ] {
        let task = vm.run_function(0, "deadline", vec![]).unwrap();
        let mut args = vec![task.clone()];
        if let Some(flag) = flag {
            args.push(Value::Bool(flag));
        }
        let result = vm.run_function(0, entry, args);
        let retired = vm.run_function(0, "retire", vec![task]);
        assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
        assert!(matches!(&result, Ok(Value::Int(value)) if *value == expected), "{result:?}");
        assert_eq!(vm.host().take_out(), stdout);
    }
}
