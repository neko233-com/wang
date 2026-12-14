use wang_core::{driver::build_sources, BufferHost, Vm};

#[test]
fn weak_upgrade_exercises_the_existing_local_handle_contract() {
    let source = include_str!("../../../tests/f2-weak-local-upgrade.test.wang");
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "checked local Weak upgrade passed\n");
}

#[test]
fn ordinary_checked_rc_cannot_be_passed_as_arc_even_from_an_arc_weak_origin() {
    let source = r#"
        fn worker(value: Arc<int64>) {}
        fn main() {
            let owner: Arc<int64> = Arc.New(42);
            let weak: Weak<int64> = owner.Downgrade();
            worker(weak.Upgrade());
        }
    "#;
    let diagnostics =
        build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
    assert!(
        diagnostics.iter().any(|diagnostic| {
            let Some(span) = diagnostic.span else {
                return false;
            };
            let fragment = &source[span.start as usize..span.end as usize];
            fragment.contains("weak.Upgrade()")
                && diagnostic.message.to_lowercase().contains("arc<int64>")
                && diagnostic.message.contains("rc<int64>")
        }),
        "{diagnostics:?}"
    );
}

#[test]
fn existing_vm_checked_rc_cast_recognizes_a_local_view_of_shared_backing() {
    let source = r#"
        fn main() {
            let owner: Arc<int64> = Arc.New(42);
            let weak = owner.Downgrade();
            {
                let erased: any = weak.Upgrade();
                let local = erased as Rc<int64>;
                AssertEq(local.Get(), 42);
            }
            AssertEq(weak.StrongCount(), 1);
        }
    "#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}
