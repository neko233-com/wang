use wang_core::{
    driver::build_sources,
    types::{InlineSum, IntTy, SumCarrier, Type},
    BufferHost, Vm,
};

#[test]
fn weak_upgrade_uses_an_owning_inline_option() {
    let source = include_str!("../../../tests/f2-weak-local-upgrade.test.wang");
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let typed = InlineSum::RcOptionI64;
    assert_eq!(typed.carrier(), SumCarrier::RcNiche);
    assert_eq!(
        typed.payload_type(wang_core::types::InlineVariant::Some),
        Some(Type::Rc(Box::new(Type::Int(IntTy::I64))))
    );
    assert_eq!(project.functions["m0::retained"].ret, typed.ty());
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    let refused = vm.run_function(0, "last_optional", Vec::new()).unwrap_err();
    assert!(refused[0]
        .message
        .contains("requires a direct checked Wang call"));
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "checked owned Weak Option passed\n");
}

#[test]
fn an_optional_weak_result_is_not_a_bare_rc_or_a_task_transport() {
    for source in [
        "fn f(weak: Weak<int64>) { let local: Rc<int64> = weak.Upgrade(); }",
        "fn f(weak: Weak<int64>) { let erased: any = weak.Upgrade(); }",
        "fn f(weak: Weak<int64>) { let list = [weak.Upgrade()]; }",
        "extern fn f(x: Option<rc<int64>>);",
        "class Holder { handle: Option<rc<int64>>; }",
        "fn worker(incoming: Option<rc<int64>>) {} fn f(weak: Weak<int64>) { Task.Launch(worker, weak.Upgrade()); }",
        "fn f(weak: Weak<int64>) { let r = weak.Upgrade(); AssertEq(r, r); }",
        "fn f(weak: Weak<int64>) { let r = weak.Upgrade(); let same = r == r; }",
    ] {
        let diagnostics = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
        assert!(diagnostics.iter().any(|d| d.code.as_deref() == Some("E_OPTION_CONTEXT")),
            "{source}: {diagnostics:?}");
    }

    let source = r#"
        fn worker(value: Arc<int64>) -> int64 { return value.Get(); }
        fn f(weak: Weak<int64>) -> int64 {
            return match (weak.Upgrade()) {
                Option.Some(local) => worker(local),
                Option.None() => 0,
            };
        }
    "#;
    let diagnostics =
        build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
    assert!(diagnostics
        .iter()
        .any(|d| d.message.contains("arc<int64>") && d.message.contains("rc<int64>")));
}

#[test]
fn supports_only_proven_weak_some_and_immutable_optional_slots() {
    for (source, code) in [
        (
            "fn f(weak: Weak<string>) { let v = weak.Upgrade(); }",
            "E_WEAK_UPGRADE_PAYLOAD",
        ),
        (
            "fn f(weak: Weak<int32>) { let v = weak.Upgrade(); }",
            "E_WEAK_UPGRADE_PAYLOAD",
        ),
        (
            "fn f(weak: Weak<int64>) { var v = weak.Upgrade(); }",
            "E_OPTION_RC_MUTABLE",
        ),
        (
            "fn f(value: Rc<int64>) { let v = Option.Some(value); }",
            "E_OPTION_RC_PRODUCER",
        ),
        (
            "fn f(value: Rc<int64>) -> Option<rc<int64>> { return Option.Some(value); }",
            "E_OPTION_RC_PRODUCER",
        ),
        ("fn f(x: Option<rc<string>>) {}", "E_OPTION_PAYLOAD"),
    ] {
        let diagnostics =
            build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
        assert!(
            diagnostics.iter().any(|d| d.code.as_deref() == Some(code)),
            "{source}: {diagnostics:?}"
        );
    }
}

#[test]
fn a_proven_live_payload_still_uses_the_existing_vm_rc_cast() {
    let source = r#"
        fn main() {
            let owner: Arc<int64> = Arc.New(42);
            let weak = owner.Downgrade();
            let value = match (weak.Upgrade()) {
                Option.Some(local) => inspect(local),
                Option.None() => 0,
            };
            AssertEq(value, 42);
            AssertEq(weak.StrongCount(), 1);
        }
        fn inspect(local: Rc<int64>) -> int64 {
            let erased: any = local;
            let checked = erased as Rc<int64>;
            return checked.Get();
        }
    "#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}
