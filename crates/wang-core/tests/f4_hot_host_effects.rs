use std::sync::Arc;

use wang_core::{driver::build_sources, CheckedProject, Host, Value, Vm};

#[derive(Default)]
struct EffectHost {
    published: Vec<i64>,
}

impl Host for EffectHost {
    fn print(&mut self, _text: &str) {}
    fn eprint(&mut self, _text: &str) {}
    fn now_ms(&mut self) -> i64 {
        0
    }

    fn call_extern(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        match (name, args) {
            ("publish_host", [Value::Int(value)]) => {
                self.published.push(*value);
                Ok(Value::Int(*value))
            }
            _ => Err(format!("unexpected host call {name}")),
        }
    }
}

fn checked(src: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), src.into())]).unwrap()
}

fn call(vm: &mut Vm<EffectHost>, name: &str) -> i64 {
    let Value::Int(value) = vm.run_function(0, name, Vec::new()).unwrap() else {
        panic!("expected int from {name}");
    };
    value
}

#[test]
fn rejected_candidate_never_publishes_a_host_effect_and_the_committed_entry_can() {
    let old = checked(
        r#"
hot var counter: int = 11;
fn advance() -> int { counter += 1; return counter; }
fn probe() -> int { return counter; }
"#,
    );
    let bad = build_sources(
        "main.wang",
        &[
            (
                "main.wang".into(),
                r#"
import "prepare.wang" as candidate;
hot var counter: int = 999;
fn stage() -> int {
    counter += 100;
    return candidate.prepare(counter);
}
let startup = stage();
fn probe() -> int { return -1; }
"#
                .into(),
            ),
            (
                "prepare.wang".into(),
                r#"
extern fn publish_host(value: int) -> int;
pub fn prepare(value: int) -> int {
    let sent = publish_host(value);
    Panic("candidate failure after a host callback");
    return sent;
}
"#
                .into(),
            ),
        ],
    )
    .unwrap();
    let good = checked(
        r#"
extern fn publish_host(value: int) -> int;
hot var counter: int = publish_host(999);
fn prepare(should_publish: bool) -> int {
    if (should_publish) { return publish_host(-1); }
    return 8;
}
let startup = prepare(false);
fn probe() -> int { return counter + startup; }
fn publish_after_commit() -> int { return publish_host(probe()); }
"#,
    );

    let mut vm = Vm::new(EffectHost::default());
    vm.load(old.clone(), false).unwrap();
    assert_eq!(call(&mut vm, "advance"), 12);
    for _ in 0..3 {
        let diagnostics = vm.load(bad.clone(), true).unwrap_err();
        assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
        assert_eq!(vm.reload_count, 0);
        assert_eq!(call(&mut vm, "probe"), 12);
        assert!(
            vm.host().published.is_empty(),
            "rejected generation published externally: {:?}",
            vm.host().published
        );
        let diagnostic = &diagnostics[0];
        assert_eq!(
            diagnostic.code.as_deref(),
            Some("E_HOT_RELOAD_UNCOMMITTED_HOST_CALL")
        );
        let file = diagnostic.file.as_ref().unwrap();
        assert!(file.path.ends_with("prepare.wang"), "{diagnostic:?}");
        let line = file.line_col(diagnostic.span.unwrap().start).0;
        assert!(
            file.line_text(line).contains("extern fn publish_host"),
            "{diagnostic:?}"
        );
        assert!(
            diagnostic.message.contains("startup") && diagnostic.message.contains("publish_host"),
            "{diagnostic:?}"
        );
    }

    vm.load(good.clone(), true).unwrap();
    assert_eq!(vm.reload_count, 1);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &good));
    assert_eq!(call(&mut vm, "probe"), 20);
    assert!(vm.host().published.is_empty()); // untaken path and preserved hot initializer
    assert_eq!(call(&mut vm, "publish_after_commit"), 20);
    assert_eq!(vm.host().published, [20]);
}

#[test]
fn ordinary_cold_load_and_first_preserving_load_keep_existing_host_bindings() {
    let project = checked(
        r#"
extern fn publish_host(value: int) -> int;
let published = publish_host(31);
fn probe() -> int { return published; }
"#,
    );
    let mut vm = Vm::new(EffectHost::default());
    vm.load(project.clone(), true).unwrap();
    assert_eq!(vm.reload_count, 0);
    assert_eq!(call(&mut vm, "probe"), 31);
    assert_eq!(vm.host().published, [31]);

    vm.load(project, false).unwrap();
    assert_eq!(vm.reload_count, 1);
    assert_eq!(call(&mut vm, "probe"), 31);
    assert_eq!(vm.host().published, [31, 31]);
}
