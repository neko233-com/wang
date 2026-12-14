use wang_core::ast::BinOp;
use wang_core::driver::build_sources;
use wang_core::ir::{Division, FloatRelation, NumericTrap};
use wang_core::{BufferHost, Vm};

#[test]
fn all_ordered_float_relations_trap_nan_on_either_side() {
    for op in [BinOp::Lt, BinOp::Le, BinOp::Gt, BinOp::Ge] {
        let relation = FloatRelation::lower(op).unwrap();
        assert_eq!(relation.unordered_trap(), Some(NumericTrap::UnorderedComparison));
        assert_eq!(relation.evaluate(f64::NAN, 1.0), Err(NumericTrap::UnorderedComparison));
        assert_eq!(relation.evaluate(1.0, f64::NAN), Err(NumericTrap::UnorderedComparison));
    }
    assert_eq!(FloatRelation::Equal.evaluate(f64::NAN, f64::NAN), Ok(false));
    assert_eq!(FloatRelation::NotEqual.evaluate(1.0, f64::NAN), Ok(true));
    assert_eq!(FloatRelation::Equal.evaluate(0.0, -0.0), Ok(true));
    assert_eq!(FloatRelation::Less.evaluate(f64::NEG_INFINITY, 0.0), Ok(true));
}

#[test]
fn divrem_guards_zero_and_repairs_only_signed_carriers() {
    for (op, wanted) in [(BinOp::Div, i64::MIN), (BinOp::Mod, 0)] {
        let signed = Division::lower(op, false).unwrap();
        assert_eq!(signed.evaluate(i64::MIN, -1), Ok(wanted));
        assert_eq!(signed.evaluate(i64::MIN, 0), Err(NumericTrap::ZeroDivisor));
        let unsigned = Division::lower(op, true).unwrap();
        assert!(unsigned.repair().is_none());
        assert_eq!(unsigned.evaluate(-1, 0), Err(NumericTrap::ZeroDivisor));
    }
}

#[test]
fn vm_observes_both_operands_before_the_unordered_error() {
    let source = include_str!("fixtures/ordered-nan.wang");
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    let diagnostics = vm.run().unwrap_err();
    assert!(diagnostics.iter().any(|d| d.message.contains("cannot compare NaN")));
    assert_eq!(vm.host().take_out(), "lhs\nrhs\n");
}
