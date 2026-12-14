use wang_core::ast::BinOp;
use wang_core::ir::{SequenceEqualityItem, SequenceEqualityPlan, SequenceKind};
use wang_core::types::{FloatTy, IntTy, Type};

#[test]
fn equality_requires_exact_checked_concrete_sequence_shape() {
    let ints = Type::Array(Box::new(Type::Int(IntTy::I32)));
    let wide = Type::Array(Box::new(Type::Int(IntTy::I64)));
    let list = Type::List(Box::new(Type::Int(IntTy::I32)));
    let floats = Type::List(Box::new(Type::Float(FloatTy::F32)));
    let readonly = Type::ReadOnlyList(Box::new(Type::Int(IntTy::I32)));
    let nested = Type::Array(Box::new(floats.clone()));
    let different_inner = Type::Array(Box::new(list.clone()));
    let enum_left = Type::List(Box::new(Type::Enum("m1::Mode".into())));
    let enum_right = Type::List(Box::new(Type::Enum("m2::Mode".into())));
    let eq = SequenceEqualityPlan::lower(BinOp::Eq, &ints, &ints)
        .unwrap()
        .unwrap();
    assert_eq!(eq.kind, SequenceKind::Array);
    assert!(eq.result(true) && !eq.result(false));
    let ne = SequenceEqualityPlan::lower(BinOp::Ne, &floats, &floats)
        .unwrap()
        .unwrap();
    assert_eq!(ne.kind, SequenceKind::List);
    assert!(ne.result(false) && !ne.result(true));
    let ne = SequenceEqualityPlan::lower(BinOp::Ne, &nested, &nested)
        .unwrap()
        .unwrap();
    assert_eq!(ne.kind, SequenceKind::Array);
    assert!(!ne.result(true));
    let SequenceEqualityItem::Nested(child) = ne.item() else {
        panic!("nested shape lost");
    };
    assert_eq!(child.kind, SequenceKind::List);
    assert!(child.result(true));
    assert!(matches!(
        child.item(),
        SequenceEqualityItem::Scalar(Type::Float(FloatTy::F32))
    ));
    assert!(
        SequenceEqualityPlan::lower(BinOp::Eq, &enum_left, &enum_left)
            .unwrap()
            .is_some()
    );
    assert!(SequenceEqualityPlan::lower(BinOp::Add, &ints, &ints)
        .unwrap()
        .is_none());
    for (a, b) in [
        (&ints, &wide),
        (&ints, &list),
        (&enum_left, &enum_right),
        (&readonly, &readonly),
        (&nested, &different_inner),
    ] {
        assert!(
            SequenceEqualityPlan::lower(BinOp::Eq, a, b)
                .unwrap()
                .is_none(),
            "{a} and {b}"
        );
    }
    for leaf in [Type::Any, Type::TypeParam, readonly] {
        let unsupported = Type::List(Box::new(Type::Array(Box::new(leaf.clone()))));
        let err = SequenceEqualityPlan::lower(BinOp::Ne, &unsupported, &unsupported).unwrap_err();
        assert_eq!(err.leaf, &leaf);
    }
}

#[test]
fn checked_shape_cursor_stops_at_the_vm_depth_bound() {
    let mut deep = Type::Int(IntTy::I64);
    for _ in 0..70 {
        deep = Type::Array(Box::new(deep));
    }
    let mut plan = SequenceEqualityPlan::lower(BinOp::Eq, &deep, &deep)
        .unwrap()
        .unwrap();
    for _ in 0..32 {
        let SequenceEqualityItem::Nested(child) = plan.item() else {
            panic!("shape stopped above the structural depth limit");
        };
        plan = child;
    }
    assert!(matches!(
        plan.item(),
        SequenceEqualityItem::BeyondDepthLimit
    ));
}
