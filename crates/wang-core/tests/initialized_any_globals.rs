use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Value, Vm};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

// Negative cases never load a project or execute an initializer.
fn rejected(source: &str, code: &str, at: &str) -> Diagnostic {
    let mut errors = checked(source).expect_err(source);
    assert_eq!(errors.len(), 1, "{source}: {errors:?}");
    let issue = errors.pop().unwrap();
    assert_eq!(issue.code.as_deref(), Some(code), "{source}: {issue:?}");
    let span = issue.span.unwrap();
    assert_eq!(&source[span.start as usize..span.end as usize], at);
    issue
}

#[test]
fn missing_dynamic_global_is_not_a_valid_default() {
    for prefix in ["let", "val", "var", "hot var", "pub var"] {
        let decl = format!("{prefix} slot: any;");
        let source = format!("{decl}\nfn main() {{}}");
        // The parser's global span starts at the binding keyword, not modifiers.
        let span = decl
            .strip_prefix("hot ")
            .or_else(|| decl.strip_prefix("pub "))
            .unwrap_or(&decl);
        let issue = rejected(&source, "E_GLOBAL_INIT_REQUIRED", span);
        assert!(issue.message.contains("`any` global needs an initializer"));
    }
    rejected(
        "var slot: any; fn main() { slot = 42; }",
        "E_GLOBAL_INIT_REQUIRED",
        "var slot: any;",
    );
}

#[test]
fn order_is_checked_at_the_read_even_when_no_handle_types_are_present() {
    for source in [
        "let slot: any = slot;",
        "let early: any = slot; var slot: any = 0;",
        "let early = slot; let slot: any = 7;",
        "let early: any = match (true) { true => slot, false => 0 }; let slot: any = 42;",
    ] {
        let issue = rejected(source, "E_GLOBAL_INIT_ORDER", "slot");
        let rhs = source.find('=').unwrap() + 1;
        assert_eq!(issue.span.unwrap().start as usize, rhs + source[rhs..].find("slot").unwrap());
        assert!(issue.notes.iter().any(|n| n.contains("`slot` has no valid default")));
    }
}

#[test]
fn transitive_read_reports_the_trigger_and_the_actual_reader() {
    let source = "let early: any = choose(true);\n\
                  var slot: any = 9;\n\
                  fn choose(flag: bool) -> any { if (flag) { return fetch(); } return 0; }\n\
                  fn fetch() -> any { return slot; }";
    let issue = rejected(source, "E_GLOBAL_INIT_ORDER", "choose(true)");
    assert!(issue.notes.iter().any(|n| n.contains("read in `fetch`") && n.contains("main.wang:4:")));
    assert!(issue.notes.iter().any(|n| n.contains("`slot` has no valid default") && n.contains("main.wang:2:")));
}

#[test]
fn a_dynamic_element_does_not_invalidate_an_empty_collection() {
    checked(
        "let initial: any = scalar; var scalar: int64 = 9;\n\
         let first = items.Len(); var items: List<any>;\n\
         let count = lookup.Len(); var lookup: Map<string, any>;\n\
         var values: [any]; var document: json; hot var saved: any = 0;",
    )
    .unwrap();
}

#[test]
fn explicit_zero_local_shadow_and_ready_forwarding_hold_real_values() {
    let project = checked(include_str!("../../../tests/initialized-any-globals.test.wang")).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    for (key, expected) in [
        ("m0::zero", 0),
        ("m0::snapshot", 0),
        ("m0::local_copy", 7),
        ("m0::later", 3),
        ("m0::last", 3),
    ] {
        assert!(
            matches!(vm.globals().get(key), Some(Value::Int(n)) if *n == expected),
            "{key}"
        );
    }
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "1234\n");
}
