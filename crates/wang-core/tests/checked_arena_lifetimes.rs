use wang_core::{driver::build_sources, ownership::E_ARENA_ENDED, BufferHost, Vm};

const BEGIN: &str = "let frame = Arena.Begin(); let slot: arenaref<int64> = frame.Alloc(42);";

fn rejects(source: &str, at: &str, message: &str) {
    let errors =
        build_sources("main.wang", &[("main.wang".into(), source.into())]).expect_err(source);
    let relevant = errors
        .iter()
        .filter(|d| d.code.as_deref() == Some(E_ARENA_ENDED))
        .collect::<Vec<_>>();
    assert_eq!(relevant.len(), 1, "{errors:?}");
    let diagnostic = relevant[0];
    let span = diagnostic.span.expect("receiver span");
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        at,
        "{errors:?}"
    );
    assert!(diagnostic.message.contains(message), "{errors:?}");
}

#[test]
fn ordinary_check_rejects_direct_slot_read_and_allocation_after_end() {
    rejects(
        &format!("fn main() {{ {BEGIN} frame.End(); Io.Println(slot.Get()); }}"),
        "slot",
        "read the slot before End",
    );
    rejects(
        &format!(
            "fn main() {{ {BEGIN} frame.End(); let extra: arenaref<int64> = frame.Alloc(1); }}"
        ),
        "frame",
        "allocate before End or use a fresh frame",
    );
}

#[test]
fn branch_and_loop_exit_facts_are_joined_only_when_the_path_reaches_the_use() {
    for source in [
        format!("fn f(flag: bool) -> int64 {{ {BEGIN} if (flag) {{ frame.End(); }} return slot.Get(); }}"),
        format!("fn f(flag: bool) -> int64 {{ {BEGIN} while (flag) {{ frame.End(); break; }} return slot.Get(); }}"),
    ] {
        rejects(&source, "slot", "read the slot before End");
    }
    let source = "fn f(flag: bool) { let frame = Arena.Begin(); while (flag) { let slot: arenaref<int64> = frame.Alloc(42); frame.End(); continue; } }";
    rejects(source, "frame", "allocate before End");
}

#[test]
fn user_methods_with_the_same_names_are_not_arena_operations() {
    let source = r#"
        class Counter {
            value: int32;
            fn End() { self.value = 5; }
            fn Get() -> int32 { return self.value; }
        }
        fn main() {
            let frame = Arena.Begin();
            let counter = new Counter { value: 0 };
            counter.End();
            AssertEq(counter.Get(), 5);
            frame.End();
        }
    "#;
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
}

#[test]
fn independent_shadowed_and_fresh_iteration_frames_keep_working() {
    let project = build_sources(
        "main.wang",
        &[(
            "main.wang".into(),
            include_str!("../../../tests/checked-arena-lifetimes.test.wang").into(),
        )],
    )
    .unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(
        vm.host().take_out(),
        "checked local arena lifetimes passed\n"
    );
}
