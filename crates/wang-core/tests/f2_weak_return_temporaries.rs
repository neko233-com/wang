use std::sync::Arc;
use wang_core::{
    ast::{Expr, ExprKind},
    checker::{CheckedProject, Res},
    driver::build_sources,
    ir::{checked_direct_temporary_call, checked_result_temporary_call, executable_body, Statement},
    types::{IntTy, Type},
};

const SOURCE: &str = include_str!("../../../tests/f2-weak-return-temporaries.test.wang");

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

fn init<'a>(project: &'a CheckedProject, name: &str) -> &'a Expr {
    let body = executable_body(project, &project.functions["m0::observe_downgrades"])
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
fn only_the_fresh_strong_operands_of_a_direct_downgrade_are_owned() {
    let project = checked(SOURCE);
    for (name, callee, slots) in [
        ("arc_only", "weak_arc", &[0_usize][..]),
        ("rc_only", "weak_rc", &[0]),
        ("first", "select_owner", &[0]),
        ("second", "select_owner", &[1]),
        ("both", "select_owner", &[0, 1]),
    ] {
        let call = init(&project, name);
        let proof = checked_direct_temporary_call(&project, call).unwrap();
        assert_eq!(proof.name, callee);
        assert_eq!(proof.module, project.entry);
        assert_eq!(proof.owned.as_slice(), slots);
        assert!(checked_result_temporary_call(&project, call).is_err());
    }
}

#[test]
fn a_weak_type_or_method_name_alone_does_not_authorize_release() {
    // These are ordinary legal functions. They need a different proof, not a diagnostic.
    let clone = "pick(owner.Clone())";
    for (definition, call) in [
        ("fn pick(x:Arc<int64>)->Arc<int64>{return x;}", clone),
        (
            "fn pick(x:Arc<int64>)->Weak<int64>{let alias=x;return alias.Downgrade();}",
            clone,
        ),
        (
            "fn pick(x:Arc<int64>)->Weak<int64>{let w=x.Downgrade();return w;}",
            clone,
        ),
        (
            "fn pick(x:Arc<int64>)->Weak<int64>{return x.Clone().Downgrade();}",
            clone,
        ),
        (
            "fn other(x:Arc<int64>)->Weak<int64>{return x.Downgrade();}
             fn pick(x:Arc<int64>)->Weak<int64>{
                 if (x.Get()>0) {return x.Downgrade();} return other(x);
             }",
            clone,
        ),
        (
            "var seen:int64=0;
             fn pick(x:Arc<int64>)->Weak<int64>{seen=x.Get();return x.Downgrade();}",
            clone,
        ),
        (
            "fn pick(x:Arc<int32>)->Weak<int32>{return x.Downgrade();}",
            "pick(Arc.New(1))",
        ),
        (
            "fn pick(x:Arc<int64>)->Weak<int64>{return x.Downgrade();}",
            "pick(owner)",
        ),
        (
            r#"@Extension("Observe")
               pub fn pick(x:Arc<int64>)->Weak<int64>{return x.Downgrade();}"#,
            "owner.Clone().Observe()",
        ),
    ] {
        let source = format!(
            "{definition} fn observe_downgrades(owner:Arc<int64>) {{
                let sample={call};
            }} fn main() {{}}"
        );
        let project = checked(&source);
        assert!(
            checked_direct_temporary_call(&project, init(&project, "sample")).is_none(),
            "{source}"
        );
    }
}

#[test]
fn every_return_must_match_the_checked_owner_and_result() {
    // Inspect the checked call certificate only. No adjusted IR is executed.
    let original = checked(SOURCE);
    let body = executable_body(&original, &original.functions["m0::select_owner"])
        .unwrap()
        .unwrap();
    let Statement::Branch { if_true, .. } = &body.instructions[0].op else {
        panic!("expected a branch");
    };
    let Statement::Return(Some(left)) = &if_true.instructions[0].op else {
        panic!("expected an early return");
    };
    let Statement::Return(Some(right)) = &body.instructions[1].op else {
        panic!("expected a fallback");
    };
    let call = init(&original, "both");
    let rejects = |p: &CheckedProject| {
        assert!(checked_direct_temporary_call(p, call).is_none());
    };
    for expr in [left, right] {
        let ExprKind::Call { callee, .. } = &expr.kind else {
            panic!("expected a method call");
        };
        let ExprKind::Field { base, .. } = &callee.kind else {
            panic!("expected a receiver");
        };
        let mut stale = (*original).clone();
        stale.resolutions[expr.id as usize] = Res::Method { name: "Get".into() };
        rejects(&stale);
        let mut stale = (*original).clone();
        stale.resolutions[base.id as usize] = Res::Global {
            module: 0,
            name: "other".into(),
        };
        rejects(&stale);
        let mut stale = (*original).clone();
        stale.types[base.id as usize] = Type::Rc(Box::new(Type::Int(IntTy::I32)));
        rejects(&stale);
        let mut stale = (*original).clone();
        stale.types[expr.id as usize] = Type::Weak(Box::new(Type::Int(IntTy::I32)));
        rejects(&stale);
    }
    let mut stale = (*original).clone();
    stale.types[call.id as usize] = Type::Weak(Box::new(Type::Int(IntTy::I32)));
    rejects(&stale);
}
