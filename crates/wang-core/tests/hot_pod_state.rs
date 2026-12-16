use std::sync::Arc;

use wang_core::{
    driver::{build_hosted_sources, build_sources},
    BufferHost, CheckedProject, Value, Vm,
};

fn checked(source: &str) -> Arc<CheckedProject> {
    build_hosted_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

#[test]
fn direct_flat_pod_hot_state_keeps_exact_bits_and_rejects_a_reordered_layout() {
    let first = r#"
        struct Position { x: int32; y: int32; }
        hot var state: Position = new Position { x: 7, y: 31 };
        fn main() { Io.Println("first"); Io.Println(state.x); Io.Println(state.y); }
    "#;
    let ordinary = build_sources("main.wang", &[("main.wang".into(), first.into())]).unwrap_err();
    assert!(ordinary
        .iter()
        .any(|d| d.message == "globals cannot contain a value struct"));
    for refused in [
        first.replace("hot var", "var"),
        first.replace("hot var", "pub hot var"),
        first.replace("state: Position =", "state ="),
    ] {
        let errors =
            build_hosted_sources("main.wang", &[("main.wang".into(), refused)]).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|d| d.message == "globals cannot contain a value struct"),
            "{errors:?}"
        );
    }
    let next = first
        .replace("x: 7, y: 31", "x: 87, y: 99")
        .replace("first", "next");
    let incompatible = next
        .replace("x: int32; y: int32;", "y: int32; x: int32;")
        .replace("fn main()", "fn bad(n: int32) -> int32 { return 1 / n; } var must_not_start: int32 = bad(0); fn main()")
        .replace("next", "bad");
    let first = checked(first);
    let next = checked(&next);
    let incompatible = checked(&incompatible);
    assert_eq!(next.value_layout("m0::Position").unwrap().size, 8);
    assert_eq!(incompatible.value_layout("m0::Position").unwrap().size, 8);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(first, false).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "first\n7\n31\n");

    vm.load(next.clone(), true).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "next\n7\n31\n");
    let Value::Record(saved) = vm.globals()["m0::state"] else {
        panic!("missing direct POD carrier")
    };
    assert_eq!(saved, [7, 31, 0, 0]);

    let errors = vm.load(incompatible, true).unwrap_err();
    assert!(
        errors.iter().any(|d| {
            d.code.as_deref() == Some("E_HOT_SCHEMA_INCOMPATIBLE")
                && d.message.contains("`state`")
                && d.message.contains("flat POD")
        }),
        "{errors:?}"
    );
    assert_eq!(vm.reload_count, 1);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &next));
    assert!(matches!(vm.globals()["m0::state"], Value::Record(bits) if bits == saved));
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "next\n7\n31\n");
}
