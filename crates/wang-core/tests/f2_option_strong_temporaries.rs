use std::sync::Arc;
use wang_core::{
    ast::Expr,
    checker::{CheckedProject, Res},
    driver::build_sources,
    ir::{checked_direct_temporary_call, checked_result_temporary_call, executable_body, Statement},
    types::{InlineSum, InlineVariant, SumPayload},
};

const SOURCE: &str = include_str!("../../../tests/f2-option-strong-temporaries.test.wang");

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

fn init<'a>(project: &'a CheckedProject, name: &str) -> &'a Expr {
    let body = executable_body(project, &project.functions["m0::observe_options"])
        .unwrap()
        .unwrap();
    body.executable_prefix()
        .iter()
        .find_map(|inst| match &inst.op {
            Statement::Bind { name: local, init } if local == name => Some(init),
            _ => None,
        })
        .unwrap()
}

#[test]
fn scalar_option_temporaries_use_the_callers_own_positions() {
    let project = checked(SOURCE);
    for (local, callee, owned) in [
        ("zero", "read_zero", &[0_usize][..]),
        ("absent", "read_zero", &[0]),
        ("wide", "read_wide", &[1]),
        ("missing", "read_wide", &[0, 1]),
    ] {
        let call = init(&project, local);
        let proof = checked_direct_temporary_call(&project, call).unwrap();
        assert_eq!(proof.name, callee);
        assert_eq!(proof.module, project.entry);
        assert_eq!(proof.owned.as_slice(), owned);
        assert!(checked_result_temporary_call(&project, call).is_err());
    }
    let constructors = checked(
        "fn pick(x:Arc<int32>, y:Rc<int32>)->Option<bool> { return Option.Some(x.Get()==y.Get()); }
         fn observe_options() { let sample = pick(Arc.New(1), Rc.New(2)); } fn main() {}",
    );
    let proof = checked_direct_temporary_call(&constructors, init(&constructors, "sample")).unwrap();
    assert_eq!(proof.owned, [0, 1]);
}

#[test]
fn an_optional_return_does_not_prove_a_borrow_by_itself() {
    for definition in [
        "fn pick(x:Arc<int32>)->Option<rc<int64>> { return Option.None(); }",
        "fn forward(x:Arc<int32>)->int32 { return x.Get(); }
         fn pick(x:Arc<int32>)->Option<int32> { return Option.Some(forward(x)); }",
        "var seen:int32=0;
         fn pick(x:Arc<int32>)->Option<int32> { seen=x.Get(); return Option.None(); }",
        "fn pick(x:Arc<int32>)->Option<int32> {
             let alias=x; return Option.Some(alias.Get());
         }",
    ] {
        let source = format!(
            "{definition} fn observe_options(owner:Arc<int32>) {{
                let sample=pick(owner.Clone());
            }} fn main() {{}}"
        );
        let project = checked(&source);
        assert!(
            checked_direct_temporary_call(&project, init(&project, "sample")).is_none(),
            "{definition}"
        );
    }
}

#[test]
fn both_the_return_layout_and_constructor_arity_are_required() {
    // Pure certificate inspection. No changed project is executed.
    let original = checked(SOURCE);
    let body = executable_body(&original, &original.functions["m0::read_zero"])
        .unwrap()
        .unwrap();
    let Statement::Branch { if_true, .. } = &body.instructions[0].op else {
        panic!("expected guarded Some");
    };
    let Statement::Return(Some(some)) = &if_true.instructions[0].op else {
        panic!("expected constructor");
    };
    let Statement::Return(Some(none)) = &body.instructions[1].op else {
        panic!("expected fallback");
    };
    for (expr, variant) in [(some, InlineVariant::None), (none, InlineVariant::Some)] {
        let mut copy = (*original).clone();
        let index = expr.id as usize;
        let layout = original.types[index].direct_inline_sum().unwrap();
        copy.resolutions[index] = Res::InlineSum { variant, layout };
        assert!(checked_direct_temporary_call(&copy, init(&copy, "zero")).is_none());
    }
    let mut copy = (*original).clone();
    copy.resolutions[some.id as usize] = Res::InlineSum {
        variant: InlineVariant::Some,
        layout: InlineSum::Option(SumPayload::Bool),
    };
    assert!(checked_direct_temporary_call(&copy, init(&copy, "zero")).is_none());
}
