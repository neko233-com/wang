use wang_core::{
    ast::ExprKind,
    checker::Res,
    driver::build_sources,
    ir::{executable_body, Code, Integer, Statement},
    types::{IntTy, Type, UIntTy},
};

#[test]
fn checked_literals_keep_exact_bits_and_signed_default() {
    let source = "// 中文\nfn main() { let top: uint64 = 0xffff_ffff_ffff_ffff; let minimum = -9223372036854775808; let default = 9223372036854775807; minimum; default; }";
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let body = executable_body(&project, &project.functions[&project.main_key().unwrap()])
        .unwrap()
        .unwrap();
    let literals: Vec<_> = body.instructions[..3]
        .iter()
        .map(|instruction| {
            let Statement::Bind { init, .. } = &instruction.op else {
                panic!("expected a binding");
            };
            init
        })
        .collect();
    assert_eq!(literals.len(), 3);
    let high = literals[0];
    assert!(matches!(high.kind, ExprKind::WideInt(u64::MAX)));
    assert_eq!(project.types[high.id as usize], Type::UInt(UIntTy::U64));
    let Res::Compute { op } = project.resolutions[high.id as usize] else {
        panic!("wide literal did not lower to checked constant");
    };
    assert_eq!(op.code, Code::Constant(-1));
    assert_eq!(op.integer, Some(Integer::Unsigned(UIntTy::U64)));
    assert_eq!(
        &source[high.span.start as usize..high.span.end as usize],
        "0xffff_ffff_ffff_ffff"
    );

    let signed = literals[1];
    assert!(matches!(signed.kind, ExprKind::Int(i64::MIN)));
    assert_eq!(
        &source[signed.span.start as usize..signed.span.end as usize],
        "-9223372036854775808"
    );
    assert!(matches!(literals[2].kind, ExprKind::Int(i64::MAX)));
    // Verify the inferred bindings at their checked uses, not a display label.
    for instruction in &body.instructions[3..] {
        let Statement::Evaluate(read) = &instruction.op else {
            panic!("expected a read");
        };
        assert_eq!(project.types[read.id as usize], Type::Int(IntTy::I64));
    }
}

#[test]
fn out_of_context_or_out_of_range_literals_fail_at_the_magnitude() {
    for (code, magnitude) in [
        ("let n = 9223372036854775808;", "9223372036854775808"),
        ("let n: int64 = 9223372036854775808;", "9223372036854775808"),
        (
            "let n: uint32 = 0x8000_0000_0000_0000;",
            "0x8000_0000_0000_0000",
        ),
        (
            "let n: float64 = 9223372036854775808;",
            "9223372036854775808",
        ),
        (
            "let n: uint64 = 18446744073709551616;",
            "18446744073709551616",
        ),
        (
            "let n: uint64 = 0x1_0000_0000_0000_0000;",
            "0x1_0000_0000_0000_0000",
        ),
        (
            "let n: int64 = -9223372036854775809;",
            "9223372036854775809",
        ),
        (
            "let n = 9223372036854775808 as int64;",
            "9223372036854775808",
        ),
        ("let n = 9223372036854775808 + 1;", "9223372036854775808"),
    ] {
        let source = format!("// 中文\nfn main() {{ {code} }}");
        let diagnostics =
            build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
        let range = diagnostics
            .iter()
            .find(|error| error.code.as_deref() == Some("E_INT_LITERAL_RANGE"))
            .unwrap_or_else(|| panic!("{code}: {diagnostics:?}"));
        let span = range.span.unwrap();
        assert_eq!(
            &source[span.start as usize..span.end as usize],
            magnitude,
            "{code}"
        );
    }
}
