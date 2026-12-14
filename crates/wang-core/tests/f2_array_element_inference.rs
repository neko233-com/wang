use wang_core::{
    driver::build_sources,
    source::Diagnostic,
    types::{FloatTy, IntTy, Type, UIntTy},
    BufferHost, CheckedProject, Value, Vm,
};

fn checked(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources(
        "main.wang",
        &[("main.wang".to_string(), source.to_string())],
    )
}

#[test]
fn widened_literals_materialize_as_the_final_numeric_kind_and_width() {
    let source = r#"
let single: float32 = 0.5;
let octet: uint8 = 7;
let floats = [1, 2, 2.5];
let singles = [16777217, single];
let unsigned = [255, octet];
let wide = [1, 2147483648];
fn main() {}
"#;
    let program = checked(source).unwrap();
    for (name, element) in [
        ("floats", Type::Float(FloatTy::F64)),
        ("singles", Type::Float(FloatTy::F32)),
        ("unsigned", Type::UInt(UIntTy::U8)),
        ("wide", Type::Int(IntTy::I64)),
    ] {
        assert_eq!(
            program.globals[&format!("m0::{name}")].ty,
            Type::Array(Box::new(element))
        );
    }
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    let first = |key: &str| {
        let Value::Array(values) = &vm.globals()[key] else {
            panic!("array global {key}");
        };
        values.borrow()[0].clone()
    };
    assert!(matches!(first("m0::floats"), Value::Float(1.0)));
    assert!(matches!(first("m0::singles"), Value::Float(16777216.0)));
    assert!(matches!(first("m0::unsigned"), Value::UInt(255)));
    assert!(matches!(first("m0::wide"), Value::Int(1)));
}

#[test]
fn narrowing_an_inferred_literal_never_stores_an_out_of_range_integer() {
    for (source, literal, expected) in [
        (
            "let small: int8 = 1; let values = [128, small];",
            "128",
            "int8",
        ),
        (
            "let small: int8 = 1; let values = [small, -129];",
            "-129",
            "int8",
        ),
        (
            "let byte_value: uint8 = 1; let values = [-1, byte_value];",
            "-1",
            "uint8",
        ),
        (
            "let byte_value: uint8 = 1; let values = [byte_value, -1];",
            "-1",
            "uint8",
        ),
        (
            "let byte_value: uint8 = 1; let values = [256, byte_value];",
            "256",
            "uint8",
        ),
    ] {
        let issues = checked(source).expect_err(source);
        let issue = issues
            .iter()
            .find(|d| {
                d.message == format!("integer literal `{literal}` does not fit in `{expected}`")
            })
            .unwrap_or_else(|| panic!("{source}: {issues:?}"));
        let span = issue.span.unwrap();
        assert_eq!(&source[span.start as usize..span.end as usize], literal);
    }
}

#[test]
fn nonliteral_narrowing_and_contextual_collection_rules_are_not_relaxed() {
    let bad = checked("let narrow: int8 = 1; let wider: int16 = 2; let values = [narrow, wider];")
        .unwrap_err();
    assert!(bad
        .iter()
        .any(|d| d.message.contains("expected `int8`, found `int16`")));
    let annotated = checked("let values: [int8] = [128];").unwrap_err();
    assert!(annotated
        .iter()
        .any(|d| d.message.contains("does not fit in `int8`")));
    checked("let values: [int64] = []; let list: List<float32> = [2, 0.5];").unwrap();
}
