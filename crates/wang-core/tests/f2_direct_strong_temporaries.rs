use wang_core::{
    ast::Expr,
    checker::CheckedProject,
    driver::build_sources,
    ir::{
        checked_direct_temporary_call, checked_result_temporary_call, executable_body, CallTarget,
        Statement,
    },
    BufferHost, Vm,
};

const SOURCE: &str = include_str!("../../../tests/f2-direct-strong-temporaries.test.wang");

fn checked(text: &str) -> std::sync::Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap()
}

fn init<'a>(project: &'a CheckedProject, name: &str) -> &'a Expr {
    let body = executable_body(project, &project.functions["m0::direct_observers"])
        .unwrap()
        .unwrap();
    body.executable_prefix()
        .iter()
        .find_map(|inst| match &inst.op {
            Statement::Bind { name: local, init } if local == name => Some(init),
            _ => None,
        })
        .unwrap()
}

#[test]
fn direct_and_extension_slots_are_relative_to_their_own_call() {
    let project = checked(SOURCE);
    for (name, target, extension, slots) in [
        ("direct", "read_pair", false, &[0_usize, 1][..]),
        ("extension", "read_offset", true, &[0, 1]),
        ("count", "read_count", false, &[0]),
        ("during", "read_during", false, &[0]),
        ("borrowed", "read_pair", false, &[1]),
        ("nested", "read_offset", true, &[0]),
        ("success", "checked_value", false, &[0]),
        ("failure", "checked_value", false, &[0]),
    ] {
        let proof = checked_direct_temporary_call(&project, init(&project, name)).unwrap();
        assert_eq!(proof.module, project.entry);
        assert_eq!(proof.name, target);
        assert_eq!(
            matches!(proof.call.target, CallTarget::Extension { .. }),
            extension
        );
        assert_eq!(proof.owned.as_slice(), slots);
    }
    let outer = checked_direct_temporary_call(&project, init(&project, "nested")).unwrap();
    let inner = checked_direct_temporary_call(&project, &outer.call.arguments()[1]).unwrap();
    assert_eq!(inner.owned, [0, 1]);

    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "direct temporary observers passed\n");
}

#[test]
fn returning_storing_forwarding_or_erasing_cannot_authorize_cleanup() {
    for (defs, arg) in [
        ("fn see(x:Arc<int32>)->Arc<int32>{return x;}", "owner.Clone()"),
        ("var count:int32=0; fn see(x:Arc<int32>)->int32{count=x.Get();return 0;}", "owner.Clone()"),
        ("fn read(x:Arc<int32>)->int32{return x.Get();} fn see(x:Arc<int32>)->int32{return read(x);}", "owner.Clone()"),
        ("fn see(x:any)->int32{return 0;}", "owner.Clone() as any"),
        ("fn make()->Arc<int32>{return Arc.New(1);} fn see(x:Arc<int32>)->int32{return x.Get();}", "make()"),
        ("fn see(x:Arc<int32>)->int32{return x.Get();}", "owner"),
    ] {
        let text = format!("{defs} fn direct_observers(owner:Arc<int32>){{let sample=see({arg});}} fn main(){{}}");
        let project = checked(&text);
        assert!(
            checked_direct_temporary_call(&project, init(&project, "sample")).is_none(),
            "{text}"
        );
    }
}

#[test]
fn a_method_with_the_same_name_is_not_an_extension() {
    let project = checked(
        "class Reader { bias:int32; fn WithOffset(x:Arc<int32>)->int32{return x.Get();} }
         fn direct_observers(r:Reader, owner:Arc<int32>){let sample=r.WithOffset(owner.Clone());}
         fn main(){}",
    );
    let source = init(&project, "sample");
    assert!(checked_direct_temporary_call(&project, source).is_none());
}

#[test]
fn extension_resolution_cannot_override_an_incompatible_signature() {
    // Inspect the certificate only. Stale metadata is never handed to a runtime.
    let original = checked(SOURCE);
    for variant in ["extern", "async", "take", "var", "generic"] {
        let mut project = (*original).clone();
        let target = project.functions.get_mut("m0::read_offset").unwrap();
        match variant {
            "extern" => target.is_extern = true,
            "async" => target.is_async = true,
            "take" => target.take_params = vec![0].into(),
            "var" => target.mutable_params = vec![1].into(),
            "generic" => target.type_params.push("T".into()),
            _ => unreachable!(),
        }
        assert!(
            checked_direct_temporary_call(&project, init(&project, "extension")).is_none(),
            "{variant}"
        );
    }
}

#[test]
fn an_ordinary_observer_does_not_relax_the_propagation_contract() {
    let project = checked(SOURCE);
    for name in ["extension", "count"] {
        let source = init(&project, name);
        assert!(checked_direct_temporary_call(&project, source).is_some());
        assert!(checked_result_temporary_call(&project, source).is_err());
    }
    let source = init(&project, "success");
    let proof = checked_result_temporary_call(&project, source)
        .unwrap()
        .unwrap();
    assert_eq!(proof.owned, [0]);

    let project = checked(
        "fn read(x:Arc<int32>)->Result<int64,int64>{return Result.Ok(x.StrongCount());}
         fn direct_observers(owner:Arc<int32>){let sample=read(owner.Clone());} fn main(){}",
    );
    let source = init(&project, "sample");
    assert!(checked_direct_temporary_call(&project, source).is_some());
    assert!(checked_result_temporary_call(&project, source).is_err());
}
