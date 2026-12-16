use wang_core::{
    ast::BinOp,
    checker::Res,
    driver::build_sources,
    ir::{executable_body, Code, Statement},
    types::{FloatTy, Type},
    BufferHost, Value, Vm,
};

#[test]
fn float_arithmetic_retains_its_vm_width_and_payload_in_any() {
    let source = r#"
fn sum(a: float64, b: float64) -> any { let out: any = a + b; return out; }
fn difference(a: float64, b: float64) -> any { let out: any = a - b; return out; }
fn product(a: float64, b: float64) -> any { let out: any = a * b; return out; }
fn quotient(a: float64, b: float64) -> any { let out: any = a / b; return out; }
fn remainder(a: float64, b: float64) -> any { let out: any = a % b; return out; }
fn remainder32(a: float32, b: float32) -> any { let out: any = a % b; return out; }
fn rounded_sum(a: float32, b: float32) -> any { let out: any = a + b; return out; }
fn main() {}
"#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    for (name, operator, width) in [
        ("sum", BinOp::Add, FloatTy::F64),
        ("difference", BinOp::Sub, FloatTy::F64),
        ("product", BinOp::Mul, FloatTy::F64),
        ("quotient", BinOp::Div, FloatTy::F64),
        ("remainder", BinOp::Mod, FloatTy::F64),
        ("remainder32", BinOp::Mod, FloatTy::F32),
    ] {
        let function = &project.functions[&format!("m0::{name}")];
        assert_eq!(function.ret, Type::Any);
        let body = executable_body(&project, function).unwrap().unwrap();
        let Statement::Bind { init, .. } = &body.instructions[0].op else { panic!("{name}"); };
        assert_eq!(project.types[init.id as usize], Type::Any, "{name}");
        let Res::Compute { op } = project.resolutions[init.id as usize] else { panic!("{name}"); };
        assert_eq!(op.code, Code::Binary(operator), "{name}");
        assert_eq!(op.result_type(Type::Any), Type::Float(width), "{name}");
    }

    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    let three_quanta = f64::from(f32::from_bits(3));
    let two_quanta = f64::from(f32::from_bits(2));
    for (name, left, right, expected_bits) in [
        ("sum", 4.5, 2.0, 6.5f64.to_bits()),
        ("difference", 4.5, 2.0, 2.5f64.to_bits()),
        ("product", 4.5, 2.0, 9.0f64.to_bits()),
        ("quotient", 4.5, 2.0, 2.25f64.to_bits()),
        ("quotient", 1.0, 0.0, f64::INFINITY.to_bits()),
        ("remainder", -9.0, 3.0, (-0.0f64).to_bits()),
        ("remainder", 1.0, 0.0, 0x7ff8_0000_0000_0000),
        ("remainder32", 1.0, three_quanta, two_quanta.to_bits()),
        ("remainder32", -9.0, 3.0, (-0.0f64).to_bits()),
        ("rounded_sum", 16_777_216.0, 1.0, 16_777_216.0f64.to_bits()),
    ] {
        let value = vm.run_function(0, name, vec![Value::Float(left), Value::Float(right)]).unwrap();
        let Value::Float(raw) = value else { panic!("{name} erased a non-float: {value:?}"); };
        assert_eq!(raw.to_bits(), expected_bits, "{name}({left}, {right})");
    }
}
