//! Real VM generation transitions. Reuse checked inputs to measure state
//! migration and recovery independently of parsing and file polling.
use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Vm};

fn checked(text: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap()
}

#[test]
fn nested_class_defaults_are_fresh_and_existing_aliases_survive() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(
        checked(
            r#"
        class Room { hp: int; }
        hot var a: Room = new Room { hp: 7 };
        hot var b: Room = a;
        hot var c: Room = new Room { hp: 8 };
        fn main() {}
    "#,
        ),
        false,
    )
    .unwrap();
    let next = checked(
        r#"
        class Stats { @default(12) level: int; name: string; }
        class Profile { stats: Stats; }
        class Room { hp: int; profile: Profile; }
        fn make() -> Room {
            return new Room { hp: 0, profile: new Profile { stats: new Stats { level: 99, name: "ignored" } } };
        }
        hot var a: Room = make();
        hot var b: Room = make();
        hot var c: Room = make();
        fn main() {
            a.hp += 1;
            a.profile.stats.level += 1;
            Io.Println(b.hp);
            Io.Println(b.profile.stats.level);
            Io.Println(c.profile.stats.level);
            AssertEq(c.profile.stats.name, "");
        }
    "#,
    );
    vm.load(next.clone(), true).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "8\n13\n12\n");
    vm.load(next, true).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "9\n14\n12\n");
}

#[test]
fn class_rename_recycled_enums_and_invalid_defaults_reject_the_whole_candidate() {
    let mut vm = Vm::new(BufferHost::new());
    let source = r#"
        enum Mode { Ready = 1 }
        class Room { mode: Mode; }
        hot var room: Room = new Room { mode: Mode.Ready };
        fn main() { Io.Println(room.mode); }
    "#;
    let good = checked(source);
    vm.load(good.clone(), false).unwrap();
    let invalid = source
        .replace("mode: Mode;", "mode: Mode; @default(128) rank: int8;")
        .replace("mode: Mode.Ready", "mode: Mode.Ready, rank: 0");
    for (bad, slot) in [
        (source.replace("Room", "Other"), "room"),
        (source.replace("Ready", "Recycled"), "room.mode"),
        (invalid, "room.rank"),
    ] {
        let errors = vm.load(checked(&bad), true).unwrap_err();
        assert!(errors[0].message.contains(slot), "{errors:?}");
        assert!(Arc::ptr_eq(vm.project().unwrap(), &good));
        assert_eq!(vm.reload_count, 0);
        vm.run().unwrap();
        assert_eq!(vm.host().take_out(), "1\n");
    }
}

#[test]
fn recursive_implicit_class_defaults_are_bounded() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked("class Root { id: int; } hot var root: Root = new Root { id: 9 }; fn main() { Io.Println(root.id); }"), false).unwrap();
    let next = checked(
        r#"
        class Node { next: Node; }
        class Root { id: int; child: Node; }
        fn make() -> Node { return make(); }
        hot var root: Root = new Root { id: 0, child: make() };
        fn main() {}
    "#,
    );
    let errors = vm.load(next, true).unwrap_err();
    assert!(errors[0].message.contains("root.child.next"), "{errors:?}");
    assert!(errors[0].message.contains("cyclic"), "{errors:?}");
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "9\n");
}

#[test]
fn changed_import_order_does_not_swap_same_named_hot_globals() {
    let build = |imports: &str| {
        let entry = format!("{imports} fn main() {{ a.Tick(); b.Tick(); }}");
        build_sources(
            "main.wang",
            &[
                ("main.wang".into(), entry),
                (
                    "a.wang".into(),
                    "hot var n: int = 1; pub fn Tick() { n += 1; Io.Println(n); }".into(),
                ),
                (
                    "b.wang".into(),
                    "hot var n: int = 100; pub fn Tick() { n += 5; Io.Println(n); }".into(),
                ),
            ],
        )
        .unwrap()
    };
    let mut vm = Vm::new(BufferHost::new());
    vm.load(
        build(r#"import "a.wang" as a; import "b.wang" as b;"#),
        false,
    )
    .unwrap();
    vm.run().unwrap();
    vm.load(
        build(r#"import "b.wang" as b; import "a.wang" as a;"#),
        true,
    )
    .unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "2\n105\n3\n110\n");
}

#[test]
fn pending_swap_waits_for_initializer_transaction_to_finish() {
    let mut vm = Vm::new(BufferHost::new());
    let next = checked("hot var n: int = 0; fn main() { Io.Println(n); }");
    Vm::<BufferHost>::publish_reload(&vm.reload_slot(), next.clone());
    vm.load(
        checked(
            "fn init() -> int { return 42; } hot var n: int = init(); fn main() { Io.Println(0); }",
        ),
        false,
    )
    .unwrap();
    assert_eq!(vm.reload_count, 0);
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "42\n");
    assert_eq!(vm.reload_count, 1);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &next));
}

#[test]
fn thousand_swaps_keep_serving_after_schema_and_initializer_failures() {
    let code = r#"
        class Room { tick: int; }
        hot var room: Room = new Room { tick: 0 };
        hot var jobs: Queue<int> = Queue.New();
        fn main() {
            room.tick += 1;
            jobs.Enqueue(room.tick);
            AssertEq(jobs.Dequeue(), room.tick);
            Io.Println(room.tick);
        }
    "#;
    let v1 = checked(code);
    let v2 = checked(&code.replace("+= 1", "+= 2"));
    let bad_type = checked(
        r#"
        class Room { tick: string; }
        hot var room: Room = new Room { tick: "bad" };
        fn main() {}
    "#,
    );
    let bad_init = checked(&format!(
        "{code} {}",
        r#"
        fn fail() -> int {
            jobs.Enqueue(-1);
            room.tick = 99999;
            Panic("injected");
            return 0;
        }
        var start: int = fail();
    "#
    ));
    let mut vm = Vm::new(BufferHost::new());
    vm.load(v1.clone(), false).unwrap();
    let mut expected = 0;
    for step in 1..=1000 {
        let (next, delta) = if step % 2 == 1 { (&v2, 2) } else { (&v1, 1) };
        vm.load(next.clone(), true).unwrap();
        for (bad, marker) in [(&bad_type, "room.tick"), (&bad_init, "injected")] {
            let errors = vm.load(bad.clone(), true).unwrap_err();
            assert!(errors[0].message.contains(marker), "{errors:?}");
            assert!(Arc::ptr_eq(vm.project().unwrap(), next));
            assert_eq!(vm.reload_count, step);
            assert_eq!(vm.run().unwrap(), 0);
            expected += delta;
            assert_eq!(vm.host().take_out(), format!("{expected}\n"));
        }
    }
}
