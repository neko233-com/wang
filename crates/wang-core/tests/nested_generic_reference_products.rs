use std::sync::Arc;

use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, Body, ConstructorPlan, Statement};
use wang_core::types::IntTy;
use wang_core::{CheckedProject, Diagnostic, Type};

const MAIN: &str = include_str!("../../../tests/fixtures/nested-generic-reference-products/main.wang");
const WEST: &str = include_str!("../../../tests/fixtures/nested-generic-reference-products/west.wang");
const EAST: &str = include_str!("../../../tests/fixtures/nested-generic-reference-products/east.wang");

fn check(main: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources(
        "main.wang",
        &[
            ("main.wang".into(), main.into()),
            ("west.wang".into(), WEST.into()),
            ("east.wang".into(), EAST.into()),
        ],
    )
}

fn bound_constructor<'a>(p: &'a CheckedProject, body: &'a Body, name: &str) -> ConstructorPlan<'a> {
    let init = body.instructions.iter().find_map(|ins| match &ins.op {
        Statement::Bind { name: binding, init } if binding.as_str() == name => Some(init),
        _ => None,
    }).expect("missing checked constructor binding");
    ConstructorPlan::lower(p, init).unwrap()
}

#[test]
fn nested_reference_products_keep_qualified_ordered_slots() {
    let p = check(MAIN).unwrap();
    let first = &p.functions[&format!("m{}::main", p.entry)];
    let a = p.modules[p.entry].aliases["west"];
    let b = p.modules[p.entry].aliases["east"];
    assert_ne!(a, b);
    assert_eq!(WEST, EAST);

    let leaf = |owner| {
        let template = format!("m{owner}::Cell");
        let instance_key = format!("m{owner}::$wang-class$Cell$int32$bool");
        let instance = &p.structs[&instance_key];
        let origin = instance.generic_instance.as_ref().unwrap();
        assert_eq!(origin.template, template);
        assert_eq!(origin.concrete_types, [Type::Int(IntTy::I32), Type::Bool]);
        assert!(!instance.is_value && p.value_layout(&instance.key).is_none());
        Type::Struct(instance_key)
    };
    let (west, east) = (leaf(a), leaf(b));
    assert_ne!(west.key(), east.key());

    let body = executable_body(&p, first).unwrap().unwrap();
    let original = bound_constructor(&p, &body, "pair");
    let reverse = bound_constructor(&p, &body, "reversed");
    let same = bound_constructor(&p, &body, "same");
    assert_eq!(original.definition.key, same.definition.key);
    assert_ne!(original.definition.key, reverse.definition.key);

    let template = format!("m{}::TilePair", p.entry);
    assert_eq!(p.structs.values().filter(|d| {
        d.generic_instance.as_ref().is_some_and(|g| g.template == template)
    }).count(), 2);
    for (plan, expected) in [(&original, [&west, &east]), (&reverse, [&east, &west])] {
        let def = plan.definition;
        assert!(!def.is_pub && !def.is_value && def.type_params.is_empty());
        assert_eq!(def.key.split("::").count(), 2);
        assert_eq!(def.key.matches("$ref_").count(), 2);
        assert!(p.value_layout(&def.key).is_none());
        assert!(!p.reflection.types.iter().any(|visible| visible.key == def.key));
        let origin = def.generic_instance.as_ref().unwrap();
        assert_eq!(origin.template, template);
        assert_eq!(origin.concrete_types.iter().collect::<Vec<_>>(), expected);

        let fields = plan.initializers().collect::<Result<Vec<_>, _>>().unwrap();
        assert_eq!(fields.len(), 2);
        for (initializer, (name, ty)) in fields.iter().zip([("right", expected[1]), ("left", expected[0])]) {
            assert_eq!(initializer.name, name);
            assert_eq!(initializer.ty, ty);
            assert_eq!(&p.types[initializer.expression.id as usize], ty);
            assert!(initializer.register.is_none());
        }
        for (name, slot) in [("LeftCell", 0), ("RightCell", 1)] {
            let key = format!("{}::{name}", def.key);
            let f = &p.functions[&key];
            assert_eq!(key.split("::").count(), 3);
            assert_eq!(&f.ret, expected[slot]);
            let origin = f.generic_instance.as_ref().unwrap();
            assert_eq!(origin.template, format!("{template}::{name}"));
            assert_eq!(origin.concrete_types.iter().collect::<Vec<_>>(), expected);
            assert!(executable_body(&p, f).unwrap().is_some());
        }
    }
    let fields: Vec<_> = original.initializers().map(Result::unwrap).collect();
    assert_ne!(fields[0].expression.id, fields[1].expression.id);
    assert!(fields[0].expression.span.start > fields[1].expression.span.start);
}

#[test]
fn nested_reference_products_stay_closed() {
    let declarations = "import \"west.wang\" as west; import \"east.wang\" as east; \
        class Outer<A,B> { readonly left:A; readonly right:B; } \
        class Plain { readonly coordinate:int32; }";
    let locals = "let w = new west.Cell { coordinate: 3, occupied: true }; \
        let e = new east.Cell { coordinate: 4, occupied: false }; \
        let pair = new Outer { left:w, right:e };";
    for (tail, expected) in [
        ("let deeper = new Outer { left: pair, right: e };", "E_GENERIC_CLASS_INFERENCE"),
        ("let plain = new Plain { coordinate: 1 }; let outside = new Outer { left:w, right:plain };", "E_GENERIC_CLASS_INFERENCE"),
        ("let erased: any = pair;", "E_GENERIC_CLASS_TARGET"),
        ("let list = [pair];", "E_GENERIC_CLASS_TARGET"),
    ] {
        let source = format!("{declarations} fn main() {{ {locals} {tail} }}");
        let issues = check(&source).unwrap_err();
        assert!(issues.iter().any(|d| d.code.as_deref() == Some(expected)), "{issues:?}");
    }
    let source = format!("{declarations} fn main() {{ let w = new west.Cell {{ coordinate: 3, occupied: true }}; let e = new east.Cell {{ coordinate: 4, occupied: false }}; var pair = new Outer {{ left:w, right:e }}; pair = new Outer {{ left:e, right:w }}; }}");
    let issues = check(&source).unwrap_err();
    assert!(issues.iter().any(|d| d.code.as_deref() == Some("E_GENERIC_CLASS_TARGET")), "{issues:?}");
}
