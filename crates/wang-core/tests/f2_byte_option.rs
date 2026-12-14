use std::sync::Arc;
use wang_core::{
    driver::{build_script, build_sources},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    BufferHost, CheckedProject, Diagnostic, Vm,
};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn byte_lookup_executes_with_the_checked_layout() {
    let project = checked(include_str!("../../../tests/f2-byte-option.test.wang")).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "optional byte lookup passed\n");
}

#[test]
fn byte_lookup_rejects_other_buffers_indexes_and_result_shapes() {
    for source in [
        r#"fn f() { Bytes.TryGetOption(b"x".View(), 0); }"#,
        r#"fn f() { Bytes.TryGetOption([0, 1], 0); }"#,
        r#"fn f(data: any) { Bytes.TryGetOption(data, 0); }"#,
        r#"fn f() { Bytes.TryGetOption(b"x", 0.5); }"#,
        r#"fn f(index: uint64) { Bytes.TryGetOption(b"x", index); }"#,
        r#"fn f() { Bytes.TryGetOption(b"x"); }"#,
    ] {
        assert!(checked(source).is_err(), "{source}");
    }
    for source in [
        r#"fn f() -> Option<bool> { return Bytes.TryGetOption(b"x", 0); }"#,
        r#"fn f() -> any { return Bytes.TryGetOption(b"x", 0); }"#,
    ] {
        assert!(
            checked(source)
                .unwrap_err()
                .iter()
                .any(|d| d.code.as_deref() == Some("E_OPTION_CONTEXT")),
            "{source}"
        );
    }
}

#[test]
fn byte_lookup_requires_bytes_capability_and_does_not_change_strict_get() {
    let source = r#"fn main() { let unused = Bytes.TryGetOption(b"x", 5); }"#;
    let mut manifest = Manifest::synthetic("f2-byte-option-policy", "f2-byte-option-policy.wang");
    manifest.modules.allow = ["Bytes", "Io"].into_iter().map(str::to_string).collect();
    manifest.modules.deny = vec!["Bytes".to_string()];
    let root = std::env::current_dir().unwrap();
    let denied_project = Project {
        entry: root.join("f2-byte-option-policy.wang"),
        root,
        manifest,
        single_file: true,
    };
    let denied = build_script(&denied_project, None, source.into(), ScriptInput::None)
        .err()
        .expect("the byte lookup must not bypass project capability denial");
    assert!(denied
        .iter()
        .any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")));

    let project = checked(source).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.set_allowed_modules(Some(&Default::default()));
    let issues = vm.load(project, false).unwrap_err();
    assert!(issues
        .iter()
        .any(|d| { d.code.as_deref() == Some("E_MODULE_DENIED") && d.message.contains("Bytes") }));
    vm.set_allowed_modules(None);
    vm.load(checked(r#"fn main() { b"x".Get(5); }"#).unwrap(), false)
        .unwrap();
    assert!(vm
        .run()
        .unwrap_err()
        .iter()
        .any(|d| d.message.contains("index") && d.message.contains("out of bounds")));
}
