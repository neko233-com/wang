use wang_core::{
    checker::Res,
    driver::build_sources,
    ir::{Code, Float32Cast},
    types::{FloatTy, Type},
};

#[test]
fn checked_binary32_cast_remembers_operand_family_after_widening() {
    let program = build_sources(
        "main.wang",
        &[("main.wang".into(), r#"
            fn from_signed(n: int64) -> float64 { return n as float32; }
            fn from_unsigned(n: uint64) -> float64 { return n as float32; }
            fn from_float(n: float64) -> float64 { return n as float32; }
        "#.into())],
    )
    .unwrap();
    let casts: Vec<_> = program
        .types
        .iter()
        .zip(&program.resolutions)
        .filter_map(|(ty, res)| match res {
            Res::Compute { op } => match op.code {
                Code::ToFloat32(cast) => {
                    assert_eq!(*ty, Type::Float(FloatTy::F64));
                    assert_eq!(op.opcode(), "cast");
                    Some(cast)
                }
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(casts.len(), 3);
    assert!(casts.contains(&Float32Cast::Signed));
    assert!(casts.contains(&Float32Cast::Unsigned));
    assert!(casts.contains(&Float32Cast::Floating));
}

#[test]
fn unsupported_concrete_operand_casts_remain_checker_errors() {
    for src in [
        "fn bad(v: bool) -> float64 { return v as float32; }",
        "fn bad(v: string) -> float64 { return v as float32; }",
    ] {
        let errors = build_sources("main.wang", &[("main.wang".into(), src.into())])
            .expect_err(src);
        assert!(errors.iter().any(|e| e.message.contains("cannot cast")), "{errors:?}");
    }
}
