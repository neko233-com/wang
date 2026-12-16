use wang_core::{
    checker::Res, driver::build_sources, ir::Code, types::{FloatTy, Type},
    BufferHost, Value, Vm,
};

#[test]
fn float64_cast_runs_before_erasure_and_validates_dynamic_source() {
    let source = r#"
var published: int32 = 0;
fn from_signed(n: int64) -> any { let boxed: any = n as float64; return boxed; }
fn from_unsigned(n: uint64) -> any { let boxed: any = n as float64; return boxed; }
fn from_dynamic(n: any) -> any {
    let boxed: any = n as float64;
    published += 1;
    return boxed;
}
fn reads_publications() -> int32 { return published; }
fn main() {}
"#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let casts = project.resolutions.iter().zip(&project.types).filter_map(|(res, context)| {
        let Res::Compute { op } = res else { return None; };
        if !op.is_float64_cast() { return None; }
        assert_eq!(op.code, Code::Cast);
        assert_eq!(*context, Type::Any);
        assert_eq!(op.result_type(Type::Any), Type::Float(FloatTy::F64));
        Some(())
    }).count();
    assert_eq!(casts, 3);

    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    // A dynamic integer is not a float, even when its value could
    // be represented. The assertion must run before publishing.
    let failure = vm.run_function(0, "from_dynamic", vec![Value::Int(7)]).unwrap_err();
    let [failure] = failure.as_slice() else { panic!("{failure:?}"); };
    assert_eq!(failure.message, "runtime error: cannot cast `any` holding `int` to `float64`");
    assert!(matches!(vm.run_function(0, "reads_publications", vec![]).unwrap(), Value::Int(0)));

    let negative_nan = 0xfff8_0000_0000_0123u64;
    for (entry, input, expected) in [
        ("from_signed", Value::Int(i64::MIN), (i64::MIN as f64).to_bits()),
        ("from_unsigned", Value::UInt(u64::MAX), (u64::MAX as f64).to_bits()),
        ("from_dynamic", Value::Float(-0.0), (-0.0f64).to_bits()),
        ("from_dynamic", Value::Float(f64::INFINITY), f64::INFINITY.to_bits()),
        ("from_dynamic", Value::Float(f64::from_bits(negative_nan)), negative_nan),
    ] {
        let value = vm.run_function(0, entry, vec![input]).unwrap();
        let Value::Float(f) = value else { panic!("{entry}: {value:?}"); };
        assert_eq!(f.to_bits(), expected, "{entry}");
    }
    assert!(matches!(vm.run_function(0, "reads_publications", vec![]).unwrap(), Value::Int(3)));
}
