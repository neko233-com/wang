//! An owned collection and its read-only contract denote one live object.
//! Each successful migration must copy that object once, never alias the prior VM graph.
use std::rc::Rc;
use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Value, Vm};

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

const LIST: &str = r#"
hot var xs: List<int> = List.New();
hot var view: ReadOnlyList<int> = xs;
fn main() {
    xs.Push(1);
    Io.Println(xs.Len());
    Io.Println(view.Len());
}
"#;

fn shares(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b))
        | (Value::List(a), Value::List(b))
        | (Value::Set(a), Value::Set(b)) => Rc::ptr_eq(a, b),
        (Value::Map(a), Value::Map(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

#[test]
fn main_safe_point_restarts_with_one_live_list_and_view() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(LIST), false).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "1\n1\n");
    let old = vm.globals()["m0::xs"].clone();
    let next = checked(&LIST.replace("Push(1)", "Push(2)"));
    Vm::<BufferHost>::publish_source_reload(&vm.reload_slot(), next.clone(), None);
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "2\n2\n");
    assert_eq!(vm.reload_count, 1);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &next));
    assert!(shares(&vm.globals()["m0::xs"], &vm.globals()["m0::view"]));
    assert!(!shares(&old, &vm.globals()["m0::xs"]));
    let Value::List(old) = old else {
        panic!("list")
    };
    assert_eq!(old.borrow().len(), 1);
}

#[test]
fn concurrent_views_of_arrays_maps_sets_and_independent_lists_keep_backing_identity() {
    let src = r#"
hot var items: [int] = [7];
hot var arrayView: ReadOnlyList<int> = items;
hot var scores: Map<string, int> = Map.New();
hot var mapView: ReadOnlyMap<string, int> = scores;
hot var flags: Set<int> = Set.New();
hot var setView: ReadOnlySet<int> = flags;
hot var xs: List<int> = List.New();
hot var first: ReadOnlyList<int> = xs;
hot var second: ReadOnlyList<int> = xs;
hot var ys: List<int> = List.New();
hot var separate: ReadOnlyList<int> = ys;
fn main() {
    items[0] += 1;
    scores.Set("key", items[0]);
    flags.Add(items[0]);
    xs.Push(items[0]);
    Io.Println(arrayView[0]);
    Io.Println(mapView.Get("key"));
    Io.Println(setView.Len());
    Io.Println(second.Len());
    Io.Println(separate.Len());
}
"#;
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(src), false).unwrap();
    for i in 1..=3 {
        let old = vm.globals().clone();
        vm.load(checked(src), true).unwrap();
        let current = vm.globals();
        for (owner, view) in [
            ("m0::items", "m0::arrayView"),
            ("m0::scores", "m0::mapView"),
            ("m0::flags", "m0::setView"),
            ("m0::xs", "m0::first"),
            ("m0::xs", "m0::second"),
            ("m0::ys", "m0::separate"),
        ] {
            assert!(shares(&old[owner], &old[view]), "{owner} before");
            assert!(shares(&current[owner], &current[view]), "{owner} after");
            assert!(!shares(&old[owner], &current[owner]), "{owner} detached");
        }
        assert!(matches!(current["m0::arrayView"], Value::Array(_)));
        assert!(!shares(&current["m0::first"], &current["m0::separate"]));
        vm.run().unwrap();
        let n = i + 7;
        assert_eq!(vm.host().take_out(), format!("{n}\n{n}\n{i}\n{i}\n0\n"));
    }
}

#[test]
fn nested_class_field_order_cannot_change_which_view_is_live() {
    for fields in [
        "owner: List<int>; view: ReadOnlyList<int>;",
        "view: ReadOnlyList<int>; owner: List<int>;",
    ] {
        let src = format!(
            r#"
class State {{ {fields} }}
fn init() -> State {{
    let owned: List<int> = List.New();
    return new State {{ owner: owned, view: owned }};
}}
hot var state: State = init();
fn main() {{
    state.owner.Push(1);
    Io.Println(state.view.Len());
}}
"#
        );
        let mut vm = Vm::new(BufferHost::new());
        vm.load(checked(&src), false).unwrap();
        vm.run().unwrap();
        vm.load(checked(&src), true).unwrap();
        vm.run().unwrap();
        assert_eq!(vm.host().take_out(), "1\n2\n", "{fields}");
    }
}

#[test]
fn incompatible_view_and_failed_initializer_keep_the_old_aliases_and_retry() {
    let mut vm = Vm::new(BufferHost::new());
    let old = checked(LIST);
    vm.load(old.clone(), false).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "1\n1\n");
    let original = vm.globals()["m0::xs"].clone();

    let changed = LIST.replace(
        "hot var view: ReadOnlyList<int> = xs;",
        "var other: List<string> = List.New(); hot var view: ReadOnlyList<string> = other;",
    );
    let errors = vm.load(checked(&changed), true).unwrap_err();
    assert_eq!(errors[0].code.as_deref(), Some("E_HOT_SCHEMA_INCOMPATIBLE"));
    assert!(errors[0].message.contains("view[0]"), "{errors:?}");

    let faulty = format!(
        r#"{LIST}
fn fail() -> int {{
    xs.Push(9);
    AssertEq(xs.Len(), view.Len());
    Panic("after staged mutation");
    return 0;
}}
var rejected: int = fail();
"#
    );
    let errors = vm.load(checked(&faulty), true).unwrap_err();
    assert!(
        errors[0].message.contains("after staged mutation"),
        "{errors:?}"
    );
    assert_eq!(vm.reload_count, 0);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
    assert!(shares(&original, &vm.globals()["m0::xs"]));
    assert!(shares(&original, &vm.globals()["m0::view"]));
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "2\n2\n");
    vm.load(checked(LIST), true).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "3\n3\n");
}
