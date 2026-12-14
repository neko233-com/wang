use wang_core::{
    checker::Res,
    driver::build_sources,
    ir::SimdOp,
    types::{FloatTy, Type},
    value::Float32x4,
};

fn build(
    source: &str,
) -> Result<std::sync::Arc<wang_core::CheckedProject>, Vec<wang_core::Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn exposes_distinct_checked_float_vector_instructions_and_width() {
    assert_ne!(Type::Float32x4.key(), Type::Int32x4.key());
    assert_eq!(std::mem::size_of::<Float32x4>(), 16);
    assert_eq!(std::mem::align_of::<Float32x4>(), 16);
    let f32 = Type::Float(FloatTy::F32);
    assert_eq!(
        SimdOp::Float32x4.signature(),
        (
            &[f32.clone(), f32.clone(), f32.clone(), f32.clone()][..],
            Type::Float32x4
        )
    );
    assert_eq!(SimdOp::LaneFloat32(3).signature().1, f32);

    let source = r#"
fn add(a: float32x4, b: float32x4) -> float32x4 {
    return Simd.AddFloat32(a, b);
}
fn main() {
    let a = Simd.Float32x4(1.0, 2.0, 3.0, 4.0);
    let b = Simd.MulFloat32(a, a);
    let result = Simd.LaneFloat32(add(a, b), 3);
}
"#;
    let checked = build(source).unwrap();
    for expected in [
        SimdOp::Float32x4,
        SimdOp::AddFloat32,
        SimdOp::MulFloat32,
        SimdOp::LaneFloat32(3),
    ] {
        assert!(
            checked
                .resolutions
                .iter()
                .any(|r| matches!(r, Res::Simd {op} if *op == expected)),
            "{expected:?}"
        );
    }
}

#[test]
fn rejects_int_vectors_unverified_lanes_and_unsupported_storage() {
    for (source, expected) in [
        ("fn x(v: float32x4) { let n = Simd.Add(v, v); } fn main() {}", "int32x4"),
        ("fn x(v: int32x4) { let n = Simd.AddFloat32(v, v); } fn main() {}", "float32x4"),
        ("fn x(v: float32x4) { let n = Simd.Lane(v, 0); } fn main() {}", "int32x4"),
        ("fn x(v: float32x4) { let n = v as int32x4; } fn main() {}", "cannot cast"),
        ("fn x(v: float32x4) { let n = v as any; } fn main() {}", "cannot cast"),
        ("fn x(v: float32x4) -> any { return v; } fn main() {}", "float32x4"),
        ("var x: float32x4; fn main() {}", "globals cannot contain"),
        ("class C { v: float32x4; } fn main() {}", "fields cannot contain"),
        ("fn x(v: [float32x4]) {} fn main() {}", "arrays cannot contain"),
        ("extern \"demo.dll\" { fn x() -> float32x4; } fn main() {}", "extern"),
        ("async fn x(v: float32x4) {} fn main() {}", "synchronous"),
        ("fn x(v: float32x4) {} fn main() { Task.Launch(x, Simd.Float32x4(1.0, 0.0, 0.0, 0.0)); }", "float32x4"),
        ("fn x(v: float32x4) { Io.Println(v); } fn main() {}", "extract individual lanes"),
        ("fn x(v: float32x4) { let eq = v == v; } fn main() {}", "compare"),
    ] {
        let diagnostics = build(source).unwrap_err();
        assert!(diagnostics.iter().any(|d| d.message.contains(expected)), "{source}: {diagnostics:?}");
    }

    for operand in ["4", "-1", "i"] {
        let source = format!("// 中文\nfn x(v: float32x4) {{ let i = 1; let f = Simd.LaneFloat32(v, {operand}); }} fn main() {{}}");
        let errors = build(&source).unwrap_err();
        let error = errors
            .iter()
            .find(|d| d.code.as_deref() == Some("E_SIMD_LANE"))
            .unwrap();
        let span = error.span.unwrap();
        assert_eq!(&source[span.start as usize..span.end as usize], operand);
    }
}
