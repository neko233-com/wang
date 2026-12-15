//! Raw pointer globals need an explicit value; null is still a valid explicit
//! value. Rejected programs are only checked, never evaluated.
use std::sync::Arc;

use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Value, Vm};

const HEALTHY: &str =
    include_str!("../../../tests/fixtures/checked-global-pointer-initialization.wang");

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn rejected(source: &str, code: &str, text: &str) -> Diagnostic {
    let mut issues = checked(source).expect_err("the initializer must be rejected before loading");
    assert_eq!(issues.len(), 1, "{source}: {issues:?}");
    let issue = issues.pop().unwrap();
    assert_eq!(issue.code.as_deref(), Some(code), "{source}: {issue:?}");
    let span = issue.span.expect("diagnostic location");
    assert_eq!(&source[span.start as usize..span.end as usize], text);
    issue
}

#[test]
fn a_global_pointer_needs_an_explicit_initializer() {
    for decl in ["var slot: ptr;", "let slot: ptr;"] {
        let source = format!("{decl}\nfn main() {{}}");
        let issue = rejected(&source, "E_GLOBAL_INIT_REQUIRED", decl);
        assert!(issue.message.contains("a `ptr` global needs an initializer"));
    }
}

#[test]
fn copying_an_unready_pointer_is_rejected_at_the_read() {
    for source in [
        "let early: ptr = later;\nlet later: ptr = Ptr.Null();\nfn main() {}",
        "let early: ptr = early;\nfn main() {}",
    ] {
        let name = if source.contains("later") { "later" } else { "early" };
        let issue = rejected(source, "E_GLOBAL_INIT_ORDER", name);
        let rhs = source.find('=').unwrap() + 1;
        assert_eq!(issue.span.unwrap().start as usize, rhs + source[rhs..].find(name).unwrap());
        assert!(issue.notes.iter().any(|note| note.contains("has no valid default")));
    }
}

#[test]
fn explicit_null_and_a_ready_copy_are_both_typed_pointer_values() {
    let project = checked(HEALTHY).unwrap();
    let entry = project.entry;
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    for name in ["selected", "snapshot"] {
        let key = format!("m{entry}::{name}");
        assert!(matches!(vm.globals().get(&key), Some(Value::Ptr(0))), "{key}");
    }
    let key = format!("m{entry}::default_count");
    assert!(matches!(vm.globals().get(&key), Some(Value::Int(0))), "{key}");
}
