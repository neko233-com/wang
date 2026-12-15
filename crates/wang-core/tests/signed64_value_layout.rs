use wang_core::{
    ast::Expr,
    driver::build_sources,
    ir::{executable_body, ConstructorPlan, DynamicFixedFieldIndex, Statement, ValueFieldKind},
    types::IntTy,
    CheckedProject, Type,
};

const PROGRAM: &str = include_str!("../../../tests/checked-signed64-value-layout.test.wang");

fn returned<'a>(project: &'a CheckedProject, name: &str) -> &'a Expr {
    let key = format!("m{}::{name}", project.entry);
    let body = executable_body(project, &project.functions[&key]).unwrap().unwrap();
    let Statement::Return(Some(expr)) = &body.instructions[0].op else {
        panic!("expected direct return")
    };
    expr
}

#[test]
fn signed64_layout_keeps_nominal_types_and_exact_two_word_projections() {
    let project = build_sources("main.wang", &[("main.wang".into(), PROGRAM.into())]).unwrap();
    let layout = |name: &str| {
        project.value_layout(&format!("m{}::{name}", project.entry)).unwrap()
    };
    let shape = |name: &str| {
        let result = layout(name);
        let fields = result.fields.iter().map(|f| (f.offset, f.size, f.align)).collect::<Vec<_>>();
        assert!(result.is_pod());
        (result.size, result.align, fields)
    };

    let padded = (16, 8, vec![(0, 4, 4), (8, 8, 8)]);
    let abutting = (16, 8, vec![(0, 16, 8)]);
    assert_eq!(shape("FrameDelta64"), padded);
    assert_eq!(shape("FrameDeltaU64"), padded);
    assert_eq!(shape("FrameStamp64"), padded);
    assert_eq!(shape("TickPair64"), abutting);
    assert_eq!(shape("TickPairU64"), abutting);
    assert_eq!(shape("Tick64"), (8, 8, vec![(0, 8, 8)]));
    assert_eq!(shape("WrappedTick64"), (16, 8, vec![(0, 8, 8), (8, 4, 4)]));

    let signed = layout("FrameDelta64");
    let unsigned = layout("FrameDeltaU64");
    assert_eq!(signed.fields[1].type_id, "int64");
    assert_eq!(unsigned.fields[1].type_id, "uint64");
    assert_ne!(signed.fingerprint(), unsigned.fingerprint());
    let signed_pair = layout("TickPair64");
    let unsigned_pair = layout("TickPairU64");
    assert_eq!(signed_pair.fields[0].type_id, "fixed-array<int64,2>");
    assert_eq!(unsigned_pair.fields[0].type_id, "fixed-array<uint64,2>");
    assert_ne!(signed_pair.fingerprint(), unsigned_pair.fingerprint());
    assert_eq!(
        layout("WrappedTick64").fields[0].nested_layout_hash.as_deref(),
        Some(layout("Tick64").fingerprint().as_str()),
    );

    let ctor = ConstructorPlan::lower(&project, returned(&project, "frame_sample")).unwrap();
    let init = ctor.initializers().nth(1).unwrap().unwrap();
    let slot = init.register.unwrap();
    assert!(matches!(slot.kind, ValueFieldKind::Int64));
    assert_eq!(slot.words(), 2..4);
    assert_eq!(project.types[init.expression.id as usize], Type::Int(IntTy::I64));

    for (name, field, intervals) in [
        ("tick_pair", 0, vec![0..2, 2..4]),
        ("aligned_stamp", 1, vec![2..4]),
    ] {
        let ctor = ConstructorPlan::lower(&project, returned(&project, name)).unwrap();
        let init = ctor.initializers().nth(field).unwrap().unwrap();
        let enclosing = init.register.unwrap();
        let ValueFieldKind::FixedArray(shape) = enclosing.kind else { panic!("fixed array") };
        assert_eq!((shape.count(), shape.stride(), shape.align()), (intervals.len(), 8, 8));
        let words = init.fixed_elements().unwrap().unwrap().map(|(element, expr)| {
            assert!(matches!(element.kind, ValueFieldKind::Int64));
            assert_eq!(project.types[expr.id as usize], Type::Int(IntTy::I64));
            element.words()
        }).collect::<Vec<_>>();
        assert_eq!(words, intervals);
    }

    let read = returned(&project, "tick_at");
    let plan = DynamicFixedFieldIndex::lower(&project, read).unwrap().unwrap();
    assert_eq!(project.types[read.id as usize], Type::Int(IntTy::I64));
    let picked = plan.legal_slots().iter().map(|slot| {
        assert!(matches!(slot.kind, ValueFieldKind::Int64));
        slot.words()
    }).collect::<Vec<_>>();
    assert_eq!(picked, [0..2, 2..4]);
}
