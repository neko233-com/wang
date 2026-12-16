use wang_core::{
    driver::build_sources,
    ir::{checked_result_temporary_call, executable_body, Statement},
    BufferHost, Vm,
};

#[test]
fn shared_plan_marks_only_the_temporary_arguments_in_order() {
    let project = build_sources(
        "main.wang",
        &[(
            "main.wang".into(),
            include_str!("../../../tests/f2-result-strong-temporaries.test.wang").into(),
        )],
    )
    .unwrap();
    let body = executable_body(&project, &project.functions["m0::called_with_new"])
        .unwrap()
        .unwrap();
    let Statement::PropagateResult { operand, .. } = &body.instructions[0].op else {
        panic!("expected existing propagation instruction");
    };
    let checked = checked_result_temporary_call(&project, operand)
        .unwrap()
        .unwrap();
    assert_eq!(checked.owned, [1, 2]);
    assert_eq!(checked.name, "observe");

    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(
        vm.host().take_out(),
        "checked Result temporary cleanup passed\n"
    );
}

#[test]
fn unproved_inline_references_are_rejected_at_the_owning_expression() {
    for (decls, argument) in [
        (
            "fn helper(x:Arc<int32>)->int32 { return x.Get(); } fn second(x:Arc<int32>)->int32 { return helper(x); } fn observe(x:Arc<int32>)->Result<int32,int32> { return Result.Ok(second(x)); }",
            "owner.Clone()",
        ),
        (
            "var saved: Arc<int32> = Arc.New(0); fn observe(x:Arc<int32>)->Result<int32,int32> { saved = x; return Result.Err(0); }",
            "owner.Clone()",
        ),
        (
            "fn observe(x:any)->Result<int32,int32> { return Result.Ok(0); }",
            "owner.Clone() as any",
        ),
        (
            "fn produce()->Arc<int32> { return Arc.New(1); } fn observe(x:Arc<int32>)->Result<int32,int32> { return Result.Ok(x.Get()); }",
            "produce()",
        ),
    ] {
        let text = format!("{decls} fn test(owner: Arc<int32>)->Result<int32,int32> {{ return Result.Ok(Result.Try(observe({argument}))); }}");
        let errors = build_sources("main.wang", &[("main.wang".into(), text.clone())]).expect_err(&text);
        let diagnostic = errors.iter().find(|d| d.code.as_deref() == Some("E_RESULT_TEMP_BORROW"))
            .unwrap_or_else(|| panic!("{text}: {errors:?}"));
        let span = diagnostic.span.expect("argument span");
        assert_eq!(&text[span.start as usize..span.end as usize], argument);
        assert!(diagnostic.message.contains("bind the reference before Result.Try"));
    }
}


const IMPLICIT_EXTENSION: &str = include_str!("../../../tests/fixtures/checked-result-extension-temporaries.wang");

fn propagated_operand<'a>(program: &'a wang_core::CheckedProject, name: &str) -> &'a wang_core::ast::Expr {
    let body = executable_body(program, &program.functions[&format!("m0::{name}")])
        .unwrap().unwrap();
    body.instructions.iter().find_map(|instruction| match &instruction.op {
        Statement::PropagateResult { operand, .. } => Some(operand),
        _ => None,
    }).expect("exact Result edge")
}

#[test]
fn implicit_result_extension_cleans_up_only_ordered_fresh_operand_slots() {
    use wang_core::ir::CallTarget;
    let project = build_sources("main.wang", &[("main.wang".into(), IMPLICIT_EXTENSION.into())]).unwrap();
    for (name, slots) in [("checked_ext", &[0, 2][..]), ("borrowed_receiver", &[2][..])] {
        let operand = propagated_operand(&project, name);
        let proof = checked_result_temporary_call(&project, operand).unwrap().unwrap();
        let CallTarget::Extension { module, name: target, receiver } = proof.call.target else {
            panic!("must not resolve as a coincidentally named ordinary function");
        };
        assert_eq!((module, target), (project.entry, "read_result"));
        assert_eq!(proof.call.operands().next().unwrap().id, receiver.id);
        assert_eq!(proof.owned.as_slice(), slots);
    }

    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "12\n123\n");
}

#[test]
fn implicit_result_extension_denies_unproved_lifetime_and_unrelated_method() {
    for prefix in [
        "var saved: Arc<int32> = Arc.New(0); fn read_result(first: Arc<int32>) -> Result<int32,int32> { saved = first; return Result.Err(1); }",
        "fn read_nested(first: Arc<int32>) -> int32 { return first.Get(); } fn read_result(first: Arc<int32>) -> Result<int32,int32> { return Result.Ok(read_nested(first)); }",
        "fn read_result(first: any) -> Result<int32,int32> { return Result.Ok(0); }",
    ] {
        let text = format!("{prefix} fn relay(owner:Arc<int32>)->Result<int32,int32> {{
            return Result.Ok(Result.Try(owner.Clone().read_result()));
        }}");
        let errors = build_sources("main.wang", &[("main.wang".into(), text.clone())]).unwrap_err();
        let denial = errors.iter().find(|d| d.code.as_deref() == Some("E_RESULT_TEMP_BORROW"))
            .unwrap_or_else(|| panic!("{text}: {errors:?}"));
        let span = denial.span.unwrap();
        assert_eq!(&text[span.start as usize..span.end as usize], "owner.Clone()");
    }

    let ordinary = r#"
class Reader {
    fn read_result(owner: Arc<int32>) -> int32 { return owner.Get(); }
}
fn main() {
    let reader = new Reader {};
    let owner = Arc.New(7);
    let value = reader.read_result(owner.Clone());
}
"#;
    let project = build_sources("main.wang", &[("main.wang".into(), ordinary.into())]).unwrap();
    let body = executable_body(&project, &project.functions["m0::main"]).unwrap().unwrap();
    let Statement::Bind { init, .. } = &body.instructions[2].op else { panic!("actual method call"); };
    assert!(matches!(project.resolutions[init.id as usize], wang_core::checker::Res::UserMethod { .. }));
    assert!(checked_result_temporary_call(&project, init).is_err());
    let not_a_result = format!("{ordinary} fn deny(reader:Reader, owner:Arc<int32>)->Result<int32,int32> {{
        return Result.Ok(Result.Try(reader.read_result(owner.Clone())));
    }}");
    let errors = build_sources("main.wang", &[("main.wang".into(), not_a_result)]).unwrap_err();
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_RESULT_PROPAGATION_OPERAND")), "{errors:?}");

    let annotated = r#"@extension("Read") pub fn read_result(x: Arc<int32>) -> Result<int32,int32> { return Result.Ok(x.Get()); }"#;
    let errors = build_sources("main.wang", &[("main.wang".into(), annotated.into())]).unwrap_err();
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_RESULT_CONTEXT")), "{errors:?}");
}
