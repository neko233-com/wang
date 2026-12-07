//! M6 runtime capability backstop: a restricted VM refuses to load a program
//! that references a module outside the allowed set, with a structured
//! diagnostic rather than a panic.

use std::collections::BTreeSet;
use std::sync::Arc;

use wang_core::driver::build_sources;
use wang_core::host::BufferHost;
use wang_core::CheckedProject;
use wang_core::Vm;

fn program() -> Arc<CheckedProject> {
    build_sources(
        "main.wang",
        &[(
            "main.wang".to_string(),
            "fn main() { io.println(\"hi\"); }".to_string(),
        )],
    )
    .expect("in-memory build failed")
}

#[test]
fn restricted_vm_rejects_out_of_policy_module() {
    let project = program();
    let mut vm = Vm::new(BufferHost::new());
    // Allow only `core`; `io` is not in the set.
    let allowed: BTreeSet<String> = BTreeSet::from(["core".to_string()]);
    vm.set_allowed_modules(Some(&allowed));

    let err = vm
        .load(project, false)
        .expect_err("load must reject the disallowed module");
    assert_eq!(err.len(), 1);
    let diag = &err[0];
    assert_eq!(diag.code.as_deref(), Some("E_MODULE_DENIED"));
    assert!(diag.message.contains("runtime module capability violation"));
}

#[test]
fn unrestricted_vm_loads_open_program() {
    let project = program();
    let mut vm = Vm::new(BufferHost::new());
    vm.set_allowed_modules(None);
    vm.load(project, false).expect("unrestricted load must succeed");
}
