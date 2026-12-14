use wang_core::{
    checker::Res,
    driver::build_sources,
    ir::{Code, Float32Arithmetic},
    types::{FloatTy, Type},
};

#[test]
fn checked_binary32_plan_survives_float64_consumers() {
    let program = build_sources(
        "main.wang",
        &[("main.wang".into(), r#"
            fn one(a: float32, b: float32) -> float64 { return a + b; }
            fn two(a: float32, b: float32) -> float64 { return a - b; }
            fn three(a: float32, b: float32) -> float64 { return a * b; }
            fn four(a: float32, b: float32) -> float64 { return a / b; }
            fn mixed(a: float32, b: float64) -> float64 { return a + b; }
            fn contextual(a: float32) -> float64 { return a + 1.0; }
        "#.into())],
    )
    .unwrap();
    let narrow: Vec<_> = program
        .resolutions
        .iter()
        .zip(&program.types)
        .filter_map(|(res, ty)| {
            let Res::Compute { op } = res else { return None };
            let Code::Float32Arithmetic(arithmetic) = op.code else { return None };
            assert_eq!(*ty, Type::Float(FloatTy::F64));
            Some(arithmetic)
        })
        .collect();
    assert_eq!(narrow.len(), 4, "{narrow:?}");
    for op in [Float32Arithmetic::Add, Float32Arithmetic::Sub,
               Float32Arithmetic::Mul, Float32Arithmetic::Div] {
        assert!(narrow.contains(&op), "{op:?}");
    }
}

#[test]
fn a_true_float64_operand_still_cannot_implicitly_narrow() {
    let result = build_sources(
        "main.wang",
        &[("main.wang".into(), "fn bad(a: float64, b: float32) -> float32 { return a+b; }".into())],
    );
    let errors = result.expect_err("mixed float64 result must not implicitly narrow");
    assert!(errors.iter().any(|e| e.message.contains("expected `float32`, found `float64`")));
}
