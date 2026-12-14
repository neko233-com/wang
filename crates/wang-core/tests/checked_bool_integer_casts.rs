use wang_core::{
    checker::Res,
    driver::build_sources,
    ir::{Code, Integer},
    types::{IntTy, UIntTy},
    BufferHost, Vm,
};

#[test]
fn checked_boolean_conversion_preserves_every_target_width_before_promotion() {
    let project = build_sources(
        "main.wang",
        &[(
            "main.wang".into(),
            include_str!("../../../tests/checked-bool-integer-casts.test.wang").into(),
        )],
    )
    .unwrap();
    let casts = project
        .resolutions
        .iter()
        .filter_map(|res| match res {
            Res::Compute { op } if op.code == Code::BooleanToInteger => {
                assert_eq!(op.opcode(), "cast");
                Some(op.integer.expect("checked integer width"))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let expected = [
        Integer::Signed(IntTy::I8),
        Integer::Signed(IntTy::I16),
        Integer::Signed(IntTy::I32),
        Integer::Signed(IntTy::I64),
        Integer::Unsigned(UIntTy::U8),
        Integer::Unsigned(UIntTy::U16),
        Integer::Unsigned(UIntTy::U32),
        Integer::Unsigned(UIntTy::U64),
    ];
    assert!(casts.iter().all(|target| expected.contains(target)));
    for target in expected {
        assert!(casts.contains(&target), "{target:?}");
    }
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(
        vm.host().take_out(),
        "checked boolean integer casts passed\n"
    );
}

#[test]
fn conversion_does_not_imply_boolean_numeric_coercion_or_floating_casts() {
    for (source, message) in [
        ("fn f(flag:bool)->uint64 { return flag; }", "type mismatch"),
        (
            "fn f(flag:bool)->float64 { return flag as float64; }",
            "cannot cast",
        ),
        (
            "fn f(s:string)->uint8 { return s as uint8; }",
            "cannot cast",
        ),
    ] {
        let errors =
            build_sources("main.wang", &[("main.wang".into(), source.into())]).expect_err(source);
        assert!(
            errors.iter().any(|e| e.message.contains(message)),
            "{source}: {errors:?}"
        );
    }
}
