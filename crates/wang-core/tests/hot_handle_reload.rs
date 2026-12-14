//! A handle tag cannot establish a different checked payload on reload.
use std::{rc::Rc, sync::Arc};
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Value, Vm};

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

const LIVE: &str = r#"
fn number() -> int64 { return 41; }
hot var local_owner: Rc<int64> = Rc.New(number());
hot var shared_owner: Arc<int64> = Arc.New(number());
hot var watch_local: Weak<int64> = local_owner.Downgrade();
hot var watch_shared: Weak<int64> = shared_owner.Downgrade();
class State { data: Rc<[int64]>; }
fn values() -> [int64] { return [13]; }
hot var state: State = new State { data: Rc.New(values()) };
fn main() {
    Io.Println(local_owner.Get());
    Io.Println(shared_owner.Get());
    let data = state.data.Get();
    Io.Println(data[0]);
}
"#;

#[test]
fn changed_payload_rejects_before_initialization_and_leaves_old_routes_live() {
    let old = checked(LIVE);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(old.clone(), false).unwrap();
    // Each candidate has exactly one retained handle, and no entry body.
    // Inspect only load rejection; never use a changed handle.
    for (declaration, slot, types) in [
        (
            "hot var local_owner: Rc<bool> = Rc.New(true);",
            "local_owner",
            "rc<int64> -> rc<bool>",
        ),
        (
            "hot var shared_owner: Arc<int32> = Arc.New(41);",
            "shared_owner",
            "arc<int64> -> arc<int32>",
        ),
        (
            "let x: Rc<bool> = Rc.New(true); hot var watch_local: Weak<bool> = x.Downgrade();",
            "watch_local",
            "weak<int64> -> weak<bool>",
        ),
        (
            "let x: Arc<bool> = Arc.New(false); hot var watch_shared: Weak<bool> = x.Downgrade();",
            "watch_shared",
            "weak<int64> -> weak<bool>",
        ),
        (
            "class State { data: Rc<[bool]>; }
             fn values() -> [bool] { return [true]; }
             hot var state: State = new State { data: Rc.New(values()) };",
            "state.data",
            "rc<[int64]> -> rc<[bool]>",
        ),
    ] {
        let candidate = checked(&format!(
            r#"
fn initialize() -> int {{ Io.Println("candidate"); return 0; }}
var marker: int = initialize();
{declaration}
"#
        ));
        let errors = vm.load(candidate, true).unwrap_err();
        assert_eq!(
            errors[0].code.as_deref(),
            Some("E_HOT_SCHEMA_INCOMPATIBLE"),
            "{errors:?}"
        );
        assert!(
            errors[0].message.contains(slot) && errors[0].message.contains(types),
            "{errors:?}"
        );
        assert!(vm.host().take_out().is_empty());
        assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
        assert_eq!(vm.reload_count, 0);
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), "41\n41\n13\n");
    }
}

#[test]
fn compatible_aliases_keep_strong_and_weak_backing_identity() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(LIVE), false).unwrap();
    let Value::Rc(local) = vm.globals()["m0::local_owner"].clone() else {
        panic!("expected Rc")
    };
    let Value::Arc(shared) = vm.globals()["m0::shared_owner"].clone() else {
        panic!("expected Arc")
    };
    let next = LIVE
        .replace("int64", "int")
        .replace("return 41;", "return 99;")
        .replace("[13]", "[27]");
    vm.load(checked(&next), true).unwrap();
    let globals = vm.globals();
    assert!(matches!(&globals["m0::local_owner"], Value::Rc(v) if Rc::ptr_eq(v, &local)));
    assert!(matches!(&globals["m0::shared_owner"], Value::Arc(v) if Arc::ptr_eq(v, &shared)));
    assert!(
        matches!(&globals["m0::watch_local"], Value::WeakRc(v) if v.ptr_eq(&Rc::downgrade(&local)))
    );
    assert!(
        matches!(&globals["m0::watch_shared"], Value::WeakArc(v) if v.ptr_eq(&Arc::downgrade(&shared)))
    );
    assert_eq!(vm.reload_count, 1);
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "41\n41\n13\n");
}
