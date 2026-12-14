use wang_core::ast::BinOp;
use wang_core::ir::{SequenceEqualityPlan, SequenceKind};
use wang_core::types::{FloatTy, IntTy, Type};

#[test]
fn only_equality_of_the_same_concrete_scalar_sequence_gets_a_plan() {
    let ints = Type::Array(Box::new(Type::Int(IntTy::I32)));
    let wide = Type::Array(Box::new(Type::Int(IntTy::I64)));
    let list = Type::List(Box::new(Type::Int(IntTy::I32)));
    let floats = Type::List(Box::new(Type::Float(FloatTy::F32)));
    let readonly = Type::ReadOnlyList(Box::new(Type::Int(IntTy::I32)));
    let nested = Type::Array(Box::new(ints.clone()));
    let erased = Type::Array(Box::new(Type::Any));
    let enum_left = Type::List(Box::new(Type::Enum("m1::Mode".into())));
    let enum_right = Type::List(Box::new(Type::Enum("m2::Mode".into())));
    let eq = SequenceEqualityPlan::lower(BinOp::Eq, &ints, &ints).unwrap();
    assert_eq!(eq.kind, SequenceKind::Array);
    assert!(eq.result(true) && !eq.result(false));
    let ne = SequenceEqualityPlan::lower(BinOp::Ne, &floats, &floats).unwrap();
    assert_eq!(ne.kind, SequenceKind::List);
    assert!(ne.result(false) && !ne.result(true));
    assert!(SequenceEqualityPlan::lower(BinOp::Eq, &enum_left, &enum_left).is_some());
    assert!(SequenceEqualityPlan::lower(BinOp::Add, &ints, &ints).is_none());
    for (a, b) in [
        (&ints, &wide),
        (&ints, &list),
        (&enum_left, &enum_right),
        (&readonly, &readonly),
        (&nested, &nested),
        (&erased, &erased),
    ] {
        assert!(SequenceEqualityPlan::lower(BinOp::Eq, a, b).is_none(), "{a} and {b}");
    }
}
