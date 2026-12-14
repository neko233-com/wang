use std::{collections::HashSet, sync::Arc};

use wang_core::{
    ast::BinOp,
    checker::{Res, SCALAR_INSTANCE_LIMIT},
    driver::build_sources,
    ir::{executable_body, Code, Inputs, Statement},
    types::{FloatTy, IntTy, UIntTy},
    BufferHost, CheckedProject, Diagnostic, Type, Vm,
};

const SOURCE: &str = include_str!("../../../tests/b04-specialized-scalar-equality.test.wang");
const EXPECTED: &str = "true\ntrue\nfalse\nfalse\n12\n";
const DECLARATION: &str = "fn same<T>(a:T,b:T)->bool { return a == b; }";

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn concrete_private_instances_reuse_the_existing_checked_comparison_plan() {
    let project = check(SOURCE).unwrap();
    let mut ids = HashSet::new();
    for (name, expected_op) in [("same", BinOp::Eq), ("different", BinOp::Ne)] {
        let key = format!("m{}::{name}", project.entry);
        let template = &project.functions[&key];
        assert!(template.is_specialization_template());
        assert_eq!(template.ret, Type::Bool);
        assert!(template.params.iter().all(|(_, ty)| {
            matches!(ty, Type::GenericSlot { declaration, ordinal: 0 } if declaration == &key)
        }));
        let instances = project
            .functions
            .values()
            .filter_map(|f| {
                f.generic_instance
                    .as_ref()
                    .filter(|g| g.template == key)
                    .map(|g| (f, g))
            })
            .collect::<Vec<_>>();
        assert_eq!(instances.len(), 5);
        for ty in [
            Type::Bool,
            Type::Int(IntTy::I8),
            Type::UInt(UIntTy::U64),
            Type::Float(FloatTy::F32),
            Type::Float(FloatTy::F64),
        ] {
            let (function, _) = instances
                .iter()
                .find(|(_, g)| g.concrete_types == [ty.clone()])
                .unwrap();
            assert!(function.type_params.is_empty() && !function.is_pub);
            assert!(!function.is_specialization_template());
            assert_eq!(function.ret, Type::Bool);
            assert!(function.params.iter().all(|(_, p)| p == &ty));
            let body = executable_body(&project, function).unwrap().unwrap();
            let Statement::Return(Some(comparison)) = &body.instructions[0].op else {
                panic!("expected a checked comparison return");
            };
            assert!(ids.insert(comparison.id));
            let Res::Compute { op } = &project.resolutions[comparison.id as usize] else {
                panic!("expected a concrete checked Compute");
            };
            assert_eq!(op.code, Code::Binary(expected_op));
            let Ok(Inputs::Binary(_, left, right)) = op.bind(comparison) else {
                panic!("expected checked equality operand trees");
            };
            assert_eq!(project.types[left.id as usize], ty);
            assert_eq!(project.types[right.id as usize], ty);
            if name == "same" && ty == Type::Float(FloatTy::F32) {
                let uses = project
                    .resolutions
                    .iter()
                    .filter(|resolution| {
                        matches!(resolution, Res::Fn { module, name, .. }
                        if *module == function.module && *name == function.name)
                    })
                    .count();
                assert!(uses >= 3, "repeated calls must share one specific instance");
            }
        }
    }
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, EXPECTED);
}

#[test]
fn the_new_predicate_refuses_nonconcrete_or_mixed_types_and_indirect_targets() {
    for (setup, expr, error_code) in [
        (
            "let a: float32 = 1.0; let b: float64 = 1.0;",
            "same(a,b)",
            "E_GENERIC_INFERENCE",
        ),
        (
            "let a: int8 = 1; let b: int16 = 1;",
            "same(a,b)",
            "E_GENERIC_INFERENCE",
        ),
        (
            "let a: uint64 = 1; let b: int64 = 1;",
            "same(a,b)",
            "E_GENERIC_INFERENCE",
        ),
        ("", "same(1,true)", "E_GENERIC_INFERENCE"),
        ("", "same(\"a\",\"a\")", "E_GENERIC_INFERENCE"),
        ("let a:any = 1;", "same(a,a)", "E_GENERIC_INFERENCE"),
        ("let a = [1];", "same(a,a)", "E_GENERIC_INFERENCE"),
        (
            "let a = new Holder { value: 1 };",
            "same(a,a)",
            "E_GENERIC_INFERENCE",
        ),
        ("", "same", "E_GENERIC_TARGET"),
    ] {
        let source = format!("class Holder<T> {{ readonly value: T; }} {DECLARATION} fn main() {{ {setup} let result = {expr}; }}");
        let errors = check(&source).unwrap_err();
        assert!(
            errors.iter().any(|d| d.code.as_deref() == Some(error_code)),
            "{source}: {errors:?}"
        );
    }
    let inherited =
        check("fn legacy<T>(x:T)->bool { return true; } fn main() { Assert(legacy(7)); }").unwrap();
    assert!(inherited
        .functions
        .values()
        .all(|f| f.generic_instance.is_none()));
}

#[test]
fn equality_uses_the_existing_instance_budget_and_qualified_keys() {
    let mut decls = String::new();
    let mut calls = String::new();
    for i in 0..SCALAR_INSTANCE_LIMIT {
        decls.push_str(&format!("fn f{i}<T>(a:T,b:T)->bool {{ return a == b; }} "));
        calls.push_str(&format!("f{i}(7,8); "));
    }
    assert!(check(&format!("{decls} fn main() {{ {calls} f0(9,9); }}")).is_ok());
    let diagnostics = check(&format!(
        "{decls} {DECLARATION} fn main() {{ {calls} same(1, 2); }}"
    ))
    .unwrap_err();
    assert!(diagnostics
        .iter()
        .any(|d| d.code.as_deref() == Some("E_GENERIC_BUDGET")));

    let project = build_sources(
        "main.wang",
        &[
            (
                "main.wang".into(),
                r#"import "a.wang" as a; import "b.wang" as b;
            fn main() { Assert(a.Test(0.0, 0.0)); Assert(!b.Test(0.0, 0.0)); }"#
                    .into(),
            ),
            (
                "a.wang".into(),
                "pub fn Test<T>(a:T,b:T)->bool { return a == b; }".into(),
            ),
            (
                "b.wang".into(),
                "pub fn Test<T>(a:T,b:T)->bool { return a != b; }".into(),
            ),
        ],
    )
    .unwrap();
    let keys = project
        .functions
        .values()
        .filter_map(|f| f.generic_instance.as_ref().map(|g| &g.template))
        .collect::<HashSet<_>>();
    assert_eq!(keys.len(), 2);
    assert!(keys.iter().all(|k| k.ends_with("::Test")));
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}
