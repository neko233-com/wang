use std::sync::Arc;

use wang_core::ast::{Expr, Stmt};
use wang_core::driver::build_sources;
use wang_core::ir::{
    constant_call, ConstantCallReason, ConstantScalar, Integer, NumericTrap,
    CONSTANT_CALL_DEPTH_LIMIT, CONSTANT_CALL_STEP_LIMIT,
};
use wang_core::types::{IntTy, UIntTy};
use wang_core::{BufferHost, CheckedProject, Vm};

fn check(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

fn call_site(project: &CheckedProject) -> (usize, &Expr) {
    let f = &project.functions[&project.main_key().unwrap()];
    let [Stmt::Return {
        value: Some(expr), ..
    }] = f.body.as_ref().unwrap().stmts.as_slice()
    else {
        panic!("one return in main");
    };
    (f.module, expr)
}

#[test]
fn evaluates_only_the_checked_integer_width_and_pure_scalar_result() {
    let project = check(
        r#"
        fn add(n: int32) -> int32 { return n + 1; }
        @Pure fn indirect(n: int32) -> int32 { return add(n) * 3; }
        fn main() -> int32 { return indirect(2147483647); }
    "#,
    );
    let (module, root) = call_site(&project);
    assert_eq!(
        constant_call(&project, Some(module), root),
        Ok(ConstantScalar::Integer {
            width: Integer::Signed(IntTy::I32),
            bits: i32::MIN.into()
        })
    );
    let project = check(
        r#"
        @Pure fn max_plus_one(n: uint32) -> uint32 { return n + 1; }
        fn main() -> uint32 { return max_plus_one(4294967295); }
    "#,
    );
    let (module, root) = call_site(&project);
    assert_eq!(
        constant_call(&project, Some(module), root),
        Ok(ConstantScalar::Integer {
            width: Integer::Unsigned(UIntTy::U32),
            bits: 0
        })
    );
    let project = check(
        r#"
        @Pure fn flip(b: bool) -> bool { return !b; }
        fn main() -> bool { return flip(true); }
    "#,
    );
    let (module, root) = call_site(&project);
    assert_eq!(
        constant_call(&project, Some(module), root),
        Ok(ConstantScalar::Bool(false))
    );
}

#[test]
fn refusing_an_effectful_or_dynamic_operand_never_runs_it() {
    for source in [
        "@Pure fn f(x:int64) -> int64 { return x + 1; } fn main() -> int64 { return f(Time.NowMs()); }",
        "@Pure fn f(x:int32) -> int32 { return x + 1; } var n:int32 = 1; fn main() -> int32 { return f(n); }",
        "fn f(x:int32) -> int32 { return x + 1; } fn main() -> int32 { return f(1); }",
        "@Pure fn f(n:int32) -> int32 { let a = n; return a; } fn main() -> int32 { return f(1); }",
        "@Pure fn f(x:float64) -> float64 { return x + 1.0; } fn main() -> float64 { return f(1.0); }",
        "@Pure fn f(x:int32) -> int32 { return x; } fn main() -> int32 { return f(1 as int32); }",
        "@Pure fn f(x:bool) -> bool { return x || !x; } fn main() -> bool { return f(true); }",
    ] {
        let project = check(source);
        let (module, root) = call_site(&project);
        assert_eq!(constant_call(&project, Some(module), root).unwrap_err().reason,
            ConstantCallReason::Unsupported, "{source}");
    }
}

fn balanced_parameter_expression(leaves: usize) -> String {
    if leaves == 1 {
        return "x".into();
    }
    let left = balanced_parameter_expression(leaves / 2);
    let right = balanced_parameter_expression(leaves - leaves / 2);
    format!("({left}+{right})")
}

#[test]
fn budgets_are_deterministic_and_fallback_keeps_existing_programs() {
    let evaluated = |leaves| {
        let sum = balanced_parameter_expression(leaves);
        check(&format!("@Pure fn sum(x:int32) -> int32 {{ return {sum}; }} fn main() -> int32 {{ return sum(1); }}"))
    };
    for (project, expected) in [
        (evaluated(CONSTANT_CALL_STEP_LIMIT / 2 - 1), None),
        (
            evaluated(CONSTANT_CALL_STEP_LIMIT / 2),
            Some(ConstantCallReason::StepLimit),
        ),
    ] {
        let (module, root) = call_site(&project);
        let result = constant_call(&project, Some(module), root);
        assert_eq!(result, constant_call(&project, Some(module), root));
        assert_eq!(result.err().map(|err| err.reason), expected);
    }
    let mut chain = format!("@Pure fn top(x:int32) -> int32 {{ return f0(x); }} fn main() -> int32 {{ return top(1); }}");
    for i in 0..CONSTANT_CALL_DEPTH_LIMIT {
        chain.push_str(&format!(
            "fn f{i}(x:int32) -> int32 {{ return f{}(x); }}",
            i + 1
        ));
    }
    chain.push_str(&format!(
        "fn f{}(x:int32) -> int32 {{ return x; }}",
        CONSTANT_CALL_DEPTH_LIMIT
    ));
    let project = check(&chain);
    let (module, root) = call_site(&project);
    assert_eq!(
        constant_call(&project, Some(module), root)
            .unwrap_err()
            .reason,
        ConstantCallReason::DepthLimit
    );
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 1);
}

#[test]
fn refusal_keeps_the_shared_trap_cause_and_original_nested_span() {
    let entry = "import \"maths.wang\" as m; fn main() -> int32 { return m.Fault(9); }";
    let helper = "@Pure pub fn Fault(n:int32) -> int32 { return guard(n); } fn guard(n:int32) -> int32 { return n / (n-n); }";
    let project = build_sources(
        "main.wang",
        &[
            ("main.wang".into(), entry.into()),
            ("maths.wang".into(), helper.into()),
        ],
    )
    .unwrap();
    let (module, root) = call_site(&project);
    let refusal = constant_call(&project, Some(module), root).unwrap_err();
    assert_eq!(
        refusal.reason,
        ConstantCallReason::Trap(NumericTrap::ZeroDivisor)
    );
    assert_ne!(refusal.module, Some(module));
    let actual = &helper[refusal.span.start as usize..refusal.span.end as usize];
    assert!(
        actual.starts_with("n /") && actual.contains("n-n"),
        "{actual:?}"
    );
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project.clone(), false).unwrap();
    let runtime = vm.run().unwrap_err();
    assert_eq!(
        runtime[0].message.strip_prefix("runtime error: "),
        Some(NumericTrap::ZeroDivisor.message())
    );
    assert_eq!(runtime[0].span, Some(refusal.span));
    assert_eq!(
        runtime[0].file.as_ref().unwrap().path,
        project.modules[refusal.module.unwrap()].source.path
    );
}
