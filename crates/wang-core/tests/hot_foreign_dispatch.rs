#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::sync::Arc;
use wang_core::{driver::build_sources, host::BufferHost, CheckedProject, Value, Vm};

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

const WIN32: &str = r#"
extern "kernel32.dll" {
    fn GetCurrentProcessId() -> uint32;
}
"#;

#[test]
fn hot_reload_refuses_checked_dll_calls_before_binding_and_preserves_the_generation() {
    let initial = checked(&format!(
        r#"{WIN32}
hot var visits: int = 7;
var observed_process: uint32 = GetCurrentProcessId();
fn current() -> int {{ return visits; }}
fn cold_process() -> uint32 {{ return observed_process; }}
"#
    ));
    let mut vm = Vm::new(BufferHost::new());
    vm.load(initial.clone(), false).unwrap();
    let expected = u64::from(std::process::id());
    assert!(
        matches!(vm.run_function(0, "cold_process", vec![]).unwrap(), Value::UInt(id) if id == expected)
    );

    // The first dispatch would succeed in a cold VM. The second has no
    // loadable library; it must report the same gate, not a loader error.
    let missing = r#"
extern "wang-w123-rollback-fixture-not-installed-47ae038f6a76479e.dll" {
    fn MissingWangW123FixtureExport() -> uint32;
}
"#;
    for (imports, name) in [
        (WIN32, "GetCurrentProcessId"),
        (missing, "MissingWangW123FixtureExport"),
    ] {
        let source = format!(
            r#"{imports}
hot var visits: int = 100;
fn stage() -> uint32 {{
    visits += 100;
    return {name}();
}}
var candidate_process: uint32 = stage();
fn current() -> int {{ return visits + 1000; }}
"#
        );
        let rejected = checked(&source);
        let errors = vm.load(rejected.clone(), true).unwrap_err();
        let [error] = errors.as_slice() else {
            panic!("expected exactly one provisional import diagnostic: {errors:?}");
        };
        assert_eq!(
            error.code.as_deref(),
            Some("E_HOT_RELOAD_UNCOMMITTED_FOREIGN_CALL")
        );
        assert!(error.message.contains(name), "{error:?}");
        assert_eq!(
            error.span,
            Some(rejected.functions[&format!("m0::{name}")].span)
        );
        assert!(Arc::ptr_eq(vm.project().unwrap(), &initial));
        assert_eq!(vm.reload_count, 0);
        assert!(matches!(
            vm.run_function(0, "current", vec![]).unwrap(),
            Value::Int(7)
        ));
    }

    // Merely declaring the import or reaching it after publication stays
    // legal. The preserving commit keeps the original hot state.
    let next = checked(&format!(
        r#"{WIN32}
hot var visits: int = 100;
fn current() -> int {{ return visits + 1000; }}
fn live_process() -> uint32 {{ return GetCurrentProcessId(); }}
"#
    ));
    vm.load(next.clone(), true).unwrap();
    assert!(Arc::ptr_eq(vm.project().unwrap(), &next));
    assert_eq!(vm.reload_count, 1);
    assert!(matches!(
        vm.run_function(0, "current", vec![]).unwrap(),
        Value::Int(1007)
    ));
    assert!(
        matches!(vm.run_function(0, "live_process", vec![]).unwrap(), Value::UInt(id) if id == expected)
    );
}
