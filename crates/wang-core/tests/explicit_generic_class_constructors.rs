use std::sync::Arc;

use wang_core::ast::{Expr, ExprKind, TypeRefKind};
use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, Body, ConstructorPlan, Statement};
use wang_core::types::IntTy;
use wang_core::{CheckedProject, Diagnostic, Type};

const MAIN: &str = include_str!("../../../tests/fixtures/explicit-generic-class-constructors/Main.wang");
const WEST: &str = include_str!("../../../tests/fixtures/explicit-generic-class-constructors/West.wang");
const EAST: &str = include_str!("../../../tests/fixtures/explicit-generic-class-constructors/East.wang");

fn check(main: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[
        ("main.wang".into(), main.into()),
        ("West.wang".into(), WEST.into()),
        ("East.wang".into(), EAST.into()),
    ])
}

fn initializer<'a>(body: &'a Body, name: &str) -> &'a Expr {
    body.instructions.iter().find_map(|ins| match &ins.op {
        Statement::Bind { name: binding, init } if binding.as_str() == name => Some(init),
        _ => None,
    }).expect("missing exact checked binding")
}

#[test]
fn explicit_and_inferred_generic_constructors_share_nominal_instances() {
    let p = check(MAIN).unwrap();
    assert_eq!(WEST, EAST);
    let west = p.modules[p.entry].aliases["west"];
    let east = p.modules[p.entry].aliases["east"];
    assert_ne!(west, east);
    let body = executable_body(&p, &p.functions[&format!("m{}::main", p.entry)])
        .unwrap().unwrap();
    let pairs = [
        ("inferred", west, [Type::Int(IntTy::I8), Type::Bool], Vec::<&str>::new()),
        ("explicit", west, [Type::Int(IntTy::I8), Type::Bool], vec!["int8", "bool"]),
        ("reversed", west, [Type::Bool, Type::Int(IntTy::I8)], vec!["bool", "int8"]),
        ("east_cell", east, [Type::Int(IntTy::I8), Type::Bool], vec!["int8", "bool"]),
    ];
    let mut instances = Vec::new();
    for (binding, owner, expected, spelling) in pairs {
        let init = initializer(&body, binding);
        let ExprKind::StructLit { type_args, .. } = &init.kind else { panic!("expected constructor") };
        assert_eq!(type_args.len(), spelling.len());
        for (arg, written) in type_args.iter().zip(spelling) {
            let TypeRefKind::Named { module: None, name, args } = &arg.kind else {
                panic!("expected exact scalar type spelling")
            };
            assert_eq!(name.as_str(), written);
            assert!(args.is_empty());
        }
        let plan = ConstructorPlan::lower(&p, init).unwrap();
        let d = plan.definition;
        let meta = d.generic_instance.as_ref().unwrap();
        assert_eq!(meta.template, format!("m{owner}::Cell"));
        assert_eq!(meta.concrete_types, expected);
        assert!(!d.is_value && !d.is_pub && p.value_layout(&d.key).is_none());
        assert_eq!(p.types[init.id as usize], Type::Struct(d.key.clone()));
        let fields = plan.initializers().collect::<Result<Vec<_>, _>>().unwrap();
        assert_eq!(fields.len(), 2);
        for (field, (wanted, slot)) in fields.iter().zip([("occupied", 1), ("coordinate", 0)]) {
            assert_eq!(field.name, wanted);
            assert_eq!(field.ty, &expected[slot]);
            assert_eq!(p.types[field.expression.id as usize], expected[slot]);
            assert!(field.register.is_none());
        }
        if binding == "explicit" {
            // The written occupied expression is later, but is planned first.
            assert!(fields[0].expression.span.start > fields[1].expression.span.start);
        }
        for (method, slot) in [("Coordinate", 0), ("Occupied", 1)] {
            let getter = &p.functions[&format!("{}::{method}", d.key)];
            assert_eq!(getter.ret, expected[slot]);
            assert_eq!(getter.generic_instance.as_ref().unwrap().concrete_types, expected);
        }
        instances.push(d.key.clone());
    }
    assert_eq!(instances[0], instances[1]);
    assert_ne!(instances[0], instances[2]);
    assert_ne!(instances[0], instances[3]);
    assert_ne!(instances[2], instances[3]);
    assert_eq!(p.structs.values().filter(|d| d.generic_instance.is_some()).count(), 3);
}

#[test]
fn explicit_generic_constructor_integer_literals_fit_without_type_erasure_or_escape() {
    let source = |body: &str| format!(
        "import \"West.wang\" as west; class Plain {{ coordinate:int32; }} fn main() {{ {body} }}"
    );
    let default_integer = check(&source("let ok = new west.Cell<int32,bool> {coordinate:7, occupied:true};")).unwrap();
    assert!(default_integer.structs.values().any(|d| d.generic_instance.as_ref().is_some_and(|g|
        g.concrete_types == [Type::Int(IntTy::I32), Type::Bool]
    )));

    let narrow_integer = check(&source("let ok = new west.Cell<int8,bool> {coordinate:-128, occupied:true};")).unwrap();
    assert!(narrow_integer.structs.values().any(|d| d.generic_instance.as_ref().is_some_and(|g|
        g.concrete_types == [Type::Int(IntTy::I8), Type::Bool]
    )));
    let overflow = check(&source("let bad = new west.Cell<int8,bool> {coordinate:128, occupied:true};")).unwrap_err();
    assert!(overflow.iter().any(|d| d.message.contains("integer literal `128` does not fit in `int8`")));

    for (body, named, diagnostic) in [
        ("let bad = new west.Cell<uint8,bool> {coordinate:-1, occupied:true};", Some("-1"), "E_INT_LITERAL_RANGE"),
        ("let small:int8 = 7; let bad = new west.Cell<int32,bool> {coordinate:small, occupied:true};", Some("small"), "E_GENERIC_CLASS_ARGS"),
        ("let bad = new west.Cell<bool,int32> {coordinate:7, occupied:true};", Some("7"), "E_GENERIC_CLASS_ARGS"),
        ("let bad = new west.Cell<int32> {coordinate:7, occupied:true};", None, "E_GENERIC_CLASS_ARGS"),
        ("let bad = new west.Cell<List<int32>,bool> {coordinate:7, occupied:true};", None, "E_GENERIC_CLASS_ARGS"),
        ("let bad = new west.Cell<any,bool> {coordinate:7, occupied:true};", Some("any"), "E_GENERIC_CLASS_ARGS"),
        ("let bad = new Plain<int32> {coordinate:7};", None, "E_GENERIC_CLASS_TARGET"),
        ("var bad:west.Cell<int32,bool> = new west.Cell<int32,bool> {coordinate:7, occupied:true};", None, "E_GENERIC_CLASS_TARGET"),
    ] {
        let src = source(body);
        let issues = check(&src).unwrap_err();
        let d = issues.iter().find(|d| d.code.as_deref() == Some(diagnostic))
            .unwrap_or_else(|| panic!("expected {diagnostic}: {issues:?}"));
        if let Some(token) = named {
            let span = d.span.unwrap();
            assert_eq!(&src[span.start as usize..span.end as usize], token);
        }
    }
}
