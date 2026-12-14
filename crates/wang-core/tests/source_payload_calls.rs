use std::collections::HashMap;

use wang_core::{
    checker::Res,
    driver::{build_sources, build_sources_with_links},
    BufferHost, Value, Vm,
};

const MAIN: &str = include_str!("../../../tests/b05-source-payload-call.test.wang");
const MOTION: &str = include_str!("../../../tests/fixtures/b05-source-payload-call/motion.wang");
const PHYSICS: &str = include_str!("../../../tests/fixtures/b05-source-payload-call/physics.wang");
const EXPECTED: &str = "-1\n7\n-8\n0\n1234\n4345\n";

fn local_sources(main: &str) -> Vec<(String, String)> {
    vec![
        ("main.wang".into(), main.into()),
        ("motion.wang".into(), MOTION.into()),
        ("other.wang".into(), MOTION.into()),
        ("physics.wang".into(), PHYSICS.into()),
    ]
}

#[test]
fn ordinary_checked_calls_return_the_same_named_value_family_by_value() {
    let program = build_sources("main.wang", &[
        ("main.wang".into(), MAIN.into()),
        ("fixtures/b05-source-payload-call/motion.wang".into(), MOTION.into()),
        ("fixtures/b05-source-payload-call/physics.wang".into(), PHYSICS.into()),
    ]).unwrap();
    let target = program.modules[program.entry].aliases["physics"];
    let mut direct = Vec::new();
    for res in &program.resolutions {
        let Res::Fn { module, name, is_extern: false, .. } = res else { continue };
        if *module == target && program.functions[&format!("m{target}::{name}")].has_payload_signature() {
            direct.push(name.as_str());
        }
    }
    direct.sort_unstable();
    assert_eq!(direct, ["Score", "Seed", "step", "step"]);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    for (name, args) in [("Seed", vec![Value::Int(-8)]), ("Score", vec![Value::Int(0)])] {
        assert!(vm.run_function(target, name, args).unwrap_err().iter().any(|d|
            d.message.contains("checked Wang source call")));
    }
    assert!(matches!(vm.run_function(target, "Trace", Vec::new()).unwrap(), Value::Int(0)));
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, EXPECTED);
}

fn rejects(main: &str, text: &str) {
    let diagnostics = build_sources("main.wang", &local_sources(main)).unwrap_err();
    assert!(diagnostics.iter().any(|d| d.code.as_deref() == Some("E_PAYLOAD_ENUM_CONTEXT")
        && d.message.contains(text)), "{diagnostics:?}");
}

#[test]
fn caller_must_import_the_actual_owner_without_erasing_the_payload() {
    rejects(
        r#"import "physics.wang" as p; fn main() { let ignored = p.Seed(0); }"#,
        "caller must directly see",
    );
    rejects(
        r#"import "physics.wang" as p; import "motion.wang" as m; import "other.wang" as o;
            fn main() { let ignored = p.step(o.Motion.Idle(), 7); }"#,
        "declarations are different",
    );
    rejects(
        r#"import "physics.wang" as p; import "motion.wang" as m; import "other.wang" as o;
            fn main() { let ignored: o.Motion = p.Seed(7); }"#,
        "declarations are different",
    );
    rejects(
        r#"import "physics.wang" as p; import "motion.wang" as m;
            fn main() { wang func p.Score(m.Motion.Idle()); }"#,
        "cannot cross task slots",
    );
}

#[test]
fn published_source_signatures_do_not_publish_callable_values_or_other_carriers() {
    rejects(
        r#"import "motion.wang" as m; fn Seed() -> m.Motion { return m.Motion.Idle(); }
            fn main() { let value = Seed; }"#,
        "cannot be used as callable values",
    );
    rejects(
        r#"import "motion.wang" as m; fn Run(state: m.Motion) { }
            fn main() { let task = Task.Launch(Run); }"#,
        "cannot be used as callable values",
    );
    for source in [
        r#"enum hidden { Idle(), Moving(int32) } fn Leak() -> hidden { return hidden.Idle(); } fn main() {}"#,
        r#"import "motion.wang" as m; import "other.wang" as o;
            fn Mix(value: m.Motion) -> o.Motion { return o.Motion.Idle(); } fn main() {}"#,
        r#"import "motion.wang" as m; extern fn Wire(state: m.Motion) -> int32; fn main() {}"#,
        r#"import "motion.wang" as m; async fn Wire(state: m.Motion) {} fn main() {}"#,
        r#"import "motion.wang" as m; @NoPanic fn Wire(state: m.Motion) {} fn main() {}"#,
    ] {
        rejects(source, "named payload enum signatures");
    }
}

#[test]
fn a_package_link_never_admits_the_source_call_even_with_a_quoted_alias() {
    let links = HashMap::from([(("main.wang".into(), "physics".into()), "physics.wang".into())]);
    for input in [
        r#"import physics as p; fn main() { let ignored = p.Seed(7); }"#,
        r#"import "physics.wang" as p; import physics as pkg;
            fn main() { let ignored = p.Seed(7); }"#,
    ] {
        // Keep the enum in the function's file so its unqualified signature
        // still resolves. The cross-file call edge itself must be refused.
        let sources = [
            ("main.wang".into(), input.into()),
            ("physics.wang".into(), format!(
                "{MOTION} fn Seed(value: int32) -> Motion {{ return Motion.Moving(value); }}"
            )),
        ];
        let diagnostics = build_sources_with_links("main.wang", &sources, &links).unwrap_err();
        assert!(diagnostics.iter().any(|d| d.code.as_deref() == Some("E_PAYLOAD_ENUM_CONTEXT")
            && d.message.contains("direct project source-file import of the function")), "{diagnostics:?}");
    }
}
