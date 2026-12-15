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
