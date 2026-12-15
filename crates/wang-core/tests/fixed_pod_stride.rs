use std::sync::Arc;
use wang_core::{
    ast::{Expr, ExprKind},
    driver::build_sources,
    ir::{executable_body, ConstructorPlan, DynamicFixedFieldIndex, FixedFieldIndex, Statement, ValueFieldKind},
    BufferHost, CheckedProject, Diagnostic, Span, Type, Value, Vm,
};

const PROGRAM: &str = include_str!("../../../tests/fixed-pod-stride.test.wang");

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn reject(source: &str, code: &str, token: Option<&str>) {
    let errors = check(source).unwrap_err();
    let expected = token.map(|s| {
        let start = source.rfind(s).unwrap();
        Span::new(start, start + s.len())
    });
    assert!(errors.iter().any(|d| {
        d.code.as_deref() == Some(code) && d.span.is_some()
            && (expected.is_none() || d.span == expected)
    }), "{source}: expected {code} at {expected:?}, got {errors:?}");
}

fn returned(p: &CheckedProject, name: &str) -> Expr {
    let body = executable_body(p, &p.functions[name]).unwrap().unwrap();
    let Statement::Return(Some(expr)) = &body.instructions[0].op else { panic!("return") };
    expr.clone()
}

#[test]
fn stride_alignment_and_exact_intervals_include_nonzero_bases() {
    let p = check(PROGRAM).unwrap();
    for (name, function, field, count, align, start) in [
        ("Wide", "wide", 0, 2, 8, 0),
        ("Edge", "segment", 0, 2, 4, 0),
        ("Tagged", "tagged", 1, 1, 4, 1),
        ("Aligned", "aligned", 1, 1, 8, 2),
    ] {
        let layout = p.value_layout(&format!("m0::{name}")).unwrap();
        assert!(layout.is_pod());
        assert_eq!((layout.size, layout.align), (16, align));
        let f = &layout.fields[field];
        assert_eq!((f.offset, f.size, f.align), (start as u32 * 4, count as u32 * 8, align));
        let expr = returned(&p, &format!("m0::{function}"));
        let plan = ConstructorPlan::lower(&p, &expr).unwrap();
        let init = plan.initializers().nth(field).unwrap().unwrap();
        let slot = init.register.unwrap();
        let ValueFieldKind::FixedArray(shape) = slot.kind else { panic!("array") };
        assert_eq!((shape.count(), shape.stride(), shape.align()), (count, 8, align));
        let mut items = init.fixed_elements().unwrap().unwrap();
        for i in 0..count {
            let first = start + 2 * i;
            assert_eq!(items.next().unwrap().0.words(), first..first + 2);
        }
        assert!(items.next().is_none());
        assert!(slot.fixed_element(count).is_none());
        assert!(slot.fixed_element(usize::MAX).is_none());
    }
    let grid = p.value_layout("m0::Grid").unwrap();
    assert_eq!((grid.size, grid.align), (16, 8));
    assert_eq!(grid.fields[0].nested_layout_hash, Some(p.value_layout("m0::Cell").unwrap().fingerprint()));
    assert_eq!(p.value_layout("m0::Wide").unwrap().fields[0].type_id, "fixed-array<uint64,2>");
    assert_eq!(p.value_layout("m0::Edge").unwrap().fields[0].type_id, "fixed-array<nominal:8:m0::Pair,2>");
}

#[test]
fn copy_preserves_high_words_zero_padding_and_evaluation_order() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(check(PROGRAM).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), concat!(
        "123456\n-6\n4294967295\n9223372039021348199\n",
        "18446744073709551615\n9223372039021348199\n"
    ));
    let wide = vm.run_function(0, "wide", vec![]).unwrap();
    assert!(matches!(wide, Value::Record([0x8123_4567, 0x8000_0000, u32::MAX, u32::MAX])));
    let arg = Value::UInt(0x8000_0000_8123_4567);
    let row = vm.run_function(0, "aligned", vec![arg]).unwrap();
    assert!(matches!(row, Value::Record([1, 0, 0x8123_4567, 0x8000_0000])));
    let edge = vm.run_function(0, "segment", vec![]).unwrap();
    let leaf = vm.run_function(0, "last", vec![edge]).unwrap();
    assert!(matches!(leaf, Value::Record([0xffff_fffa, u32::MAX, 0, 0])));
}

#[test]
fn grouped_fingerprints_use_child_shape_not_loader_keys_or_direct_field_hash() {
    let sample = |imports: &str, first: &str, field: &str| {
        let p = build_sources("main.wang", &[
            ("main.wang".into(), format!("{imports} struct Edge {{ xy: {field}; }} fn main() {{}}")),
            ("pair.wang".into(), format!("pub struct Pair {{ x: {first}; y: int32; }}")),
            ("spare.wang".into(), "pub fn ignore() {}".into()),
        ]).unwrap();
        let row = p.value_layout("m0::Edge").unwrap();
        (row.fingerprint(), row.fields[0].type_id.clone(), row.fields[0].nested_layout_hash.clone())
    };
    let a = r#"import "pair.wang" as child; import "spare.wang" as spare;"#;
    let b = r#"import "spare.wang" as spare; import "pair.wang" as child;"#;
    let first = sample(a, "int32", "[child.Pair; 2]");
    let reordered = sample(b, "int32", "[child.Pair; 2]");
    assert_ne!(first.1, reordered.1);
    assert_eq!(first.0, reordered.0);
    assert_eq!(first.2, reordered.2);
    assert_ne!(first.0, sample(a, "float32", "[child.Pair; 2]").0);
    let one = sample(a, "int32", "[child.Pair; 1]");
    let plain = sample(a, "int32", "child.Pair");
    assert_eq!(one.2, plain.2);
    assert_ne!(one.0, plain.0);
}

#[test]
fn nominal_initializers_and_projections_are_rechecked_not_just_bit_width() {
    let mut p = check(PROGRAM).unwrap();
    let expr = returned(&p, "m0::segment");
    let index = returned(&p, "m0::last");
    let item_id = {
        let plan = ConstructorPlan::lower(&p, &expr).unwrap();
        let init = plan.initializers().next().unwrap().unwrap();
        let mut elements = init.fixed_elements().unwrap().unwrap();
        elements.nth(1).unwrap().1.id as usize
    };
    let p = Arc::get_mut(&mut p).unwrap();
    let proof = FixedFieldIndex::lower(p, &index).unwrap().unwrap();
    assert_eq!(proof.slot.words(), 2..4);
    // Cell is also two words, but is not Pair.
    let saved = std::mem::replace(&mut p.types[item_id], Type::Struct("m0::Cell".into()));
    assert!(ConstructorPlan::lower(p, &expr).unwrap().initializers().any(|item| item.is_err()));
    p.types[item_id] = saved;
    p.types[index.id as usize] = Type::Struct("m0::Cell".into());
    assert!(FixedFieldIndex::lower(p, &index).is_err());
}

#[test]
fn owner_cycles_overflow_and_equal_width_nominal_mismatch_are_not_pod() {
    reject(include_str!("../../../tests/fixtures/fixed-pod/wrong-name.wang.txt"),
        "E_FIXED_ARRAY_INIT", Some("other"));
    let cross = build_sources("main.wang", &[
        ("main.wang".into(), r#"import "a.wang" as a; import "b.wang" as b;
            struct Edge { points: [a.Pair; 1]; }
            fn make(other: b.Pair) -> Edge { return new Edge { points: [other] }; }
            fn main() {}"#.into()),
        ("a.wang".into(), "pub struct Pair { x: int32; y: int32; }".into()),
        ("b.wang".into(), "pub struct Pair { x: int32; y: int32; }".into()),
    ]).unwrap_err();
    assert!(cross.iter().any(|d| d.code.as_deref() == Some("E_FIXED_ARRAY_INIT")));
    for decl in [
        "struct Bad { words: [uint64; 3]; }",
        "struct Bad { tag: int32; words: [uint64; 2]; }",
        "struct P { x: int32; y: int32; } struct Bad { points: [P; 3]; }",
        "struct Bad { children: [Bad; 1]; }",
        "struct A { items: [B; 1]; } struct B { a: A; }",
        "struct own { id: uint32; p: Arc<int64>; } struct Bad { refs: [own; 1]; }",
    ] {
        reject(&format!("{decl} fn main() {{}}"), "E_VALUE_LAYOUT", None);
    }
    reject("class C { x: uint32; } struct Bad { refs: [C; 1]; } fn main() {}",
        "E_FIXED_ARRAY_ELEMENT", Some("C"));
    reject("struct Bad { refs: [Arc<int64>; 1]; } fn main() {}",
        "E_FIXED_ARRAY_ELEMENT", Some("Arc"));
    let mut chain = "struct R1 { x: uint64; }".to_string();
    for i in 2..=16 {
        chain.push_str(&format!(" struct R{i} {{ link: [R{}; 1]; }}", i - 1));
    }
    check(&format!("{chain} fn main() {{}}")).unwrap();
    reject(&format!("{chain} struct R17 {{ link: [R16; 1]; }} fn main() {{}}"),
        "E_VALUE_LAYOUT", None);
}

#[test]
fn runtime_inline_index_uses_exact_field_and_checked_int32_operand() {
    let source = "struct Dual { tag: int32; left: [int32; 1]; right: [int32; 1]; }
        fn read(d: Dual, lane: int32) -> int32 { return d.left[lane]; } fn main() {}";
    let mut project = check(source).unwrap();
    let expr = returned(&project, "m0::read");
    let proof = DynamicFixedFieldIndex::lower(&project, &expr).unwrap().unwrap();
    assert_eq!(proof.legal_slots().len(), 1);
    assert_eq!(proof.checked_slot(0).unwrap().words(), 1..2);
    for index in [i64::MIN, -1, 1, i64::from(i32::MAX), i64::MAX] {
        assert!(proof.checked_slot(index).is_none());
    }
    let mut same_shape_other_field = expr.clone();
    let ExprKind::Index { base, .. } = &mut same_shape_other_field.kind else {
        panic!("runtime index");
    };
    let ExprKind::Field { name, .. } = &mut base.kind else { panic!("checked field") };
    *name = "right".into();
    assert!(DynamicFixedFieldIndex::lower(&project, &same_shape_other_field).is_err());
    let mut other_operand = expr.clone();
    let ExprKind::Index { index, .. } = &mut other_operand.kind else { panic!("runtime index") };
    index.id = expr.id;
    assert!(DynamicFixedFieldIndex::lower(&project, &other_operand).is_err());
    let p = Arc::get_mut(&mut project).unwrap();
    let wang_core::checker::Res::DynamicFixedFieldIndex { owner, .. } = &mut p.resolutions[expr.id as usize]
        else { panic!("dynamic field proof") };
    *owner = "m0::Other".into();
    assert!(DynamicFixedFieldIndex::lower(p, &expr).is_err());

    check("struct R { items: [int32; 2]; } fn read(r: R) -> int32 { return r.items[0 + 1]; } fn main() {}").unwrap();
    // The normal consumer covers all three widths and evaluates both operands
    // in order; this unit checks it without executing any fixture.
    check(include_str!("../../../tests/fixtures/dynamic-inline-pod-index.wang")).unwrap();
}

#[test]
fn literal_range_and_runtime_index_type_are_checked_without_array_fallback() {
    let pre = "struct P { x: uint32; y: uint32; } struct Edge { points: [P; 2]; }";
    for index in ["lane", "-1", "2", "0.0 + 1.0"] {
        reject(&format!(
            "{pre} fn read(e: Edge, lane: int64) -> P {{ return e.points[{index}]; }} fn main() {{}}"
        ), "E_FIXED_ARRAY_INDEX", Some(index));
    }
    reject(&format!("{pre} fn bad(e: Edge) {{ let all = e.points; }} fn main() {{}}"),
        "E_FIXED_ARRAY_CONTEXT", Some("e.points"));
    reject(&format!("{pre} fn bad(p: P) -> Edge {{ return new Edge {{ points: [p] }}; }} fn main() {{}}"),
        "E_FIXED_ARRAY_INIT", Some("[p]"));
    for item in ["-1", "signed"] {
        reject(&format!(
            "struct W {{ a: [uint64; 1]; }} fn bad(signed: int) -> W {{ return new W {{ a: [{item}] }}; }} fn main() {{}}"
        ), "E_VALUE_UNSIGNED_INIT", Some(item));
    }
}
