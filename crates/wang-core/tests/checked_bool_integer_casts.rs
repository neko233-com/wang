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

#[test]
fn checked_integer_to_bool_keeps_boolean_payload_under_erasure() {
    let source = r#"
fn boxed_signed(n: int32) -> any { return n as bool; }
fn boxed_unsigned(n: uint64) -> any { return n as bool; }
fn main() {
    let wrapped_zero: any = (256 as int8) as bool;
    let wrapped_nonzero: any = ((-129) as int8) as bool;
    let maximum: uint64 = 18446744073709551615;
    Assert(!(wrapped_zero as bool));
    Assert(wrapped_nonzero as bool);
    Assert(!(boxed_signed(0) as bool));
    Assert(boxed_signed(-2147483648) as bool);
    Assert(boxed_unsigned(maximum) as bool);
    Io.Println("integer bool erasure passed");
}
"#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let kinds = project.resolutions.iter().zip(&project.types).filter_map(|(res, contextual)| {
        let Res::Compute { op } = res else { return None; };
        let Code::IntegerToBoolean(source) = op.code else { return None; };
        assert_eq!(op.opcode(), "cast");
        Some((source, contextual.clone()))
    }).collect::<Vec<_>>();
    assert_eq!(kinds.len(), 4);
    for (lane, context, count) in [
        (Integer::Signed(IntTy::I8), wang_core::Type::Any, 2),
        (Integer::Signed(IntTy::I32), wang_core::Type::Bool, 1),
        (Integer::Unsigned(UIntTy::U64), wang_core::Type::Bool, 1),
    ] {
        assert_eq!(kinds.iter().filter(|(origin, ty)| *origin == lane && *ty == context).count(),
            count, "{kinds:?}");
    }
    for name in ["boxed_signed", "boxed_unsigned"] {
        assert_eq!(project.functions[&format!("m0::{name}")].ret, wang_core::Type::Any);
    }
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    let actual = vm.run_function(0, "boxed_unsigned", vec![wang_core::Value::UInt(u64::MAX)]).unwrap();
    assert!(matches!(actual, wang_core::Value::Bool(true)), "{actual:?}");
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "integer bool erasure passed\n");
}

#[test]
fn integer_to_bool_is_not_an_implicit_conversion() {
    for source in [
        "fn f(n: int32) -> bool { return n; }",
        "fn f(n: uint64) -> bool { let p: bool = n; return p; }",
        "fn f(x: float32) -> bool { return x as bool; }",
    ] {
        let issues = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
        assert!(issues.iter().any(|d| d.message.contains("type mismatch") || d.message.contains("cannot cast")),
            "{source}: {issues:?}");
    }
}
