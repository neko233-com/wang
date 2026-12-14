use std::sync::Arc;

use wang_core::{driver::build_sources, BufferHost, CheckedProject, Value, Vm};

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

const ORIGINAL: &str = r#"
hot var visits: int = 10;
fn main() { visits += 1; Io.Println(visits); }
"#;

#[test]
fn hot_entry_rejects_before_initialization_then_commits_and_releases_old_project() {
    let mut vm = Vm::new(BufferHost::new());
    vm.host().args.push("restored".into());
    let original = checked(ORIGINAL);
    let old = Arc::downgrade(&original);
    vm.load(original, false).unwrap();
    let slot = vm.reload_slot();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "11\n");

    let library = checked(
        r#"
fn init() -> int { Io.Println("must not initialize"); return 1; }
let marker: int = init();
fn read() -> int { return marker; }
"#,
    );
    let rejected = Arc::downgrade(&library);
    Vm::<BufferHost>::publish_reload_with_notice(&slot, library, "must not announce".into());
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "12\n");
    let rejection = vm.host().take_err();
    assert!(rejection.contains("no `fn main()`"), "{rejection}");
    assert!(!rejection.contains("must not announce"));
    assert_eq!(vm.reload_count, 0);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &old.upgrade().unwrap()));
    assert!(rejected.upgrade().is_none());

    for (source, expected) in [
        ("fn main(value: int) { Io.Println(value); }", "13\n"),
        ("fn main(a: int, b: int) { Io.Println(a + b); }", "14\n"),
    ] {
        let bad = checked(source);
        let rejected = Arc::downgrade(&bad);
        Vm::<BufferHost>::publish_source_reload(&slot, bad, Some(["Io".to_owned()].into()));
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), expected);
        let rejection = vm.host().take_err();
        assert!(rejection.contains("E_HOT_RELOAD_ENTRY"), "{rejection}");
        assert!(rejection.contains("[string]"), "{rejection}");
        assert_eq!(vm.reload_count, 0);
        assert!(Arc::ptr_eq(vm.project().unwrap(), &old.upgrade().unwrap()));
        assert!(rejected.upgrade().is_none());
    }

    // This would be a policy widening had the rejected source restricted the VM.
    let replacement = checked(
        r#"
hot var visits: int = 999;
fn main(args: [string]) { visits += 10; Io.Println(args[0]); Io.Println(visits); }
"#,
    );
    let live = Arc::downgrade(&replacement);
    Vm::<BufferHost>::publish_source_reload(
        &slot,
        replacement,
        Some(["Io".to_owned(), "Bytes".to_owned()].into()),
    );
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_err(), "");
    assert_eq!(vm.host().take_out(), "restored\n24\n");
    assert_eq!(vm.reload_count, 1);
    assert!(old.upgrade().is_none());
    assert!(Arc::ptr_eq(vm.project().unwrap(), &live.upgrade().unwrap()));
    drop(vm);
    assert!(live.upgrade().is_none());
}

#[test]
fn hot_entry_repeated_publications_release_superseded_and_retired_generations() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(ORIGINAL), false).unwrap();
    let slot = vm.reload_slot();
    for round in 1..=32 {
        let retired = Arc::downgrade(vm.project().unwrap());
        let obsolete = checked("fn obsolete() {}");
        let superseded = Arc::downgrade(&obsolete);
        Vm::<BufferHost>::publish_reload_with_notice(&slot, obsolete, "stale".into());
        Vm::<BufferHost>::publish_reload_with_notice(&slot, checked(ORIGINAL), format!("v{round}"));
        assert!(superseded.upgrade().is_none());
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), format!("{}\n", 10 + round));
        assert_eq!(vm.host().take_err(), format!("v{round}\n"));
        assert_eq!(vm.reload_count, round);
        assert!(retired.upgrade().is_none());
    }
}

#[test]
fn hot_entry_does_not_require_main_for_named_hosted_calls() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked("fn read() -> int { return 1; }"), false)
        .unwrap();
    assert!(matches!(
        vm.run_function(0, "read", vec![]),
        Ok(Value::Int(1))
    ));
    vm.load(checked("fn read() -> int { return 2; }"), true)
        .unwrap();
    assert!(matches!(
        vm.run_function(0, "read", vec![]),
        Ok(Value::Int(2))
    ));
    assert_eq!(vm.reload_count, 1);
    assert!(vm.run().unwrap_err()[0].message.contains("no `fn main()`"));
}

#[test]
fn hot_entry_cold_run_does_not_pass_an_array_to_a_non_array_parameter() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked("fn main(value: int) { Io.Println(value); }"), false)
        .unwrap();
    assert!(vm.run().unwrap_err()[0].message.contains("[string]"));
    assert_eq!(vm.host().take_out(), "");
}
