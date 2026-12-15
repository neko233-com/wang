use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, ResultSuccess, Statement};

const CHECKOUT: &str = include_str!("../../../tests/fixtures/scoped-inline-result-checkout.wang");

fn rewrite(source: &str, before: &str, after: &str) -> String {
    assert_eq!(source.matches(before).count(), 1);
    source.replacen(before, after, 1)
}

#[test]
fn scoped_inline_result_checked_batch_has_the_real_single_propagation_edge() {
    let project = build_sources("checkout.wang", &[("checkout.wang".into(), CHECKOUT.into())])
        .expect("legitimate closed scoped worker");
    for key in ["m0::checkout_batch", "m0::quote", "m0::catalog"] {
        assert!(project.may_unwind_fallible_task(key), "{key}");
    }
    assert!(!project.may_unwind_fallible_task("m0::main"));

    let helper = &project.functions["m0::quote"];
    let body = executable_body(&project, helper).unwrap().unwrap();
    let sites: Vec<_> = body.executable_prefix().iter().filter_map(|inst| match &inst.op {
        Statement::PropagateResult { success, operand, plan } => Some((success, operand, plan)),
        _ => None,
    }).collect();
    let [(ResultSuccess::Bind(name), operand, plan)] = sites.as_slice() else {
        panic!("one direct immutable result binding");
    };
    assert_eq!(name.as_str(), "cents");
    assert_eq!(plan.input(), plan.output());
    assert_eq!(project.types[operand.id as usize].direct_inline_sum(), Some(plan.input()));
}

#[test]
fn scoped_inline_result_rejects_a_bare_carrier_return_ok_or_effectful_producer() {
    let bare = rewrite(CHECKOUT, "let cents = Result.Try(catalog(sku));",
        "let offered = catalog(sku); let cents = Result.Try(offered);");
    let return_ok = rewrite(CHECKOUT,
        "let cents = Result.Try(catalog(sku));\n    return Result.Ok(cents + fee.Get());",
        "return Result.Ok(Result.Try(catalog(sku)));");
    let effectful = rewrite(CHECKOUT, "fn catalog(sku: int64) -> Result<int64, int32> {",
        "fn catalog(sku: int64) -> Result<int64, int32> { Io.Println(sku);");
    for src in [bare, return_ok, effectful] {
        let diags = build_sources("checkout.wang", &[("checkout.wang".into(), src)])
            .err().expect("the checker must refuse, never try to execute");
        assert!(diags.iter().any(|d| d.code.as_deref() == Some("E_TASK_FAILURE_UNPROVEN")
            && d.message.contains("Result.Try is not a checked scoped task return edge")), "{diags:?}");
    }
}

#[test]
fn scoped_inline_result_does_not_authorize_an_unlinked_ordinary_task() {
    let ordinary = rewrite(CHECKOUT, "Task.LaunchFallible(checkout_batch);", "Task.Launch(checkout_batch);");
    let project = build_sources("checkout.wang", &[("checkout.wang".into(), ordinary)])
        .expect("the ordinary source was not newly rejected");
    for key in ["m0::checkout_batch", "m0::quote", "m0::catalog"] {
        assert!(!project.may_unwind_fallible_task(key), "{key}");
    }
}
