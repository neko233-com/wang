//! The only program executed has all dependencies ready. Other cases only
//! check resolved source, including both sides of an unknown control edge.
use std::sync::Arc;
use wang_core::driver::build_sources;
use wang_core::{BufferHost, CheckedProject, Diagnostic, Vm};

const HEALTHY: &str = include_str!("../../../tests/fixtures/cold-local-interface-flow.wang");

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn replace_once(source: &str, before: &str, after: &str) -> String {
    assert_eq!(source.matches(before).count(), 1, "{before}");
    source.replacen(before, after, 1)
}

fn rejects(source: &str) {
    let issues = check(source).unwrap_err();
    assert_eq!(issues.len(), 1, "{issues:?}");
    let issue = &issues[0];
    assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
    let span = issue.span.unwrap();
    let trigger = "choose(ready.Len() > 0, false)";
    assert_eq!(span.start as usize, source.find(trigger).unwrap());
    assert_eq!(&source[span.start as usize..span.end as usize], trigger);
    assert!(issue.notes[0].contains("read in `Late.read` at "));
    assert!(issue.notes[1].contains("`later` has no valid default"));
}

#[test]
fn initialized_receivers_are_selected_at_runtime() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(check(HEALTHY).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "23\n64\n33\n");
}

#[test]
fn all_reaching_if_paths_supply_nominal_candidates() {
    let source = replace_once(HEALTHY, "new Alternate { offset: 20 }", "new Late { offset: 20 }");
    rejects(&source);
    let source = replace_once(HEALTHY, "new Early { offset: 30 }", "new Late { offset: 30 }");
    rejects(&source);
}

#[test]
fn zero_iterations_keep_the_entry_value_and_breaks_keep_the_loop_assignment() {
    let zero = replace_once(HEALTHY, "new Early { offset: 30 }", "new Late { offset: 30 }");
    rejects(&zero);
    let breaks = replace_once(HEALTHY, "new Alternate { offset: 40 }", "new Late { offset: 40 }");
    rejects(&breaks);
    let empty = replace_once(&breaks, "while (once)", "while (false)");
    check(&empty).unwrap();

    // Distinct continue edges leave the same scope on either side of a
    // declaration. Their backedges meet only after that local is dropped.
    let continued = replace_once(
        HEALTHY,
        "while (once) {\n        reader = new Alternate { offset: 40 };\n        break;\n    }",
        "var remaining = once; while (remaining) { remaining = false;
         if (prefer) { continue; } let extra = 1;
         if (once) { reader = new Late { offset: 40 }; continue; } }",
    );
    rejects(&continued);
}

#[test]
fn an_early_return_or_shadow_does_not_supply_the_outer_receiver() {
    let returning = replace_once(
        HEALTHY,
        "reader = new Alternate { offset: 20 };",
        "reader = new Late { offset: 20 }; return 9;",
    );
    check(&returning).unwrap();
    let shadow = replace_once(
        HEALTHY,
        "reader = new Alternate { offset: 20 };",
        "let reader: Reader = new Late { offset: 20 };",
    );
    check(&shadow).unwrap();
    let real_read = replace_once(
        &shadow,
        "let reader: Reader = new Late { offset: 20 };",
        "let reader: Reader = new Late { offset: 20 }; return reader.read();",
    );
    rejects(&real_read);
}

#[test]
fn an_unproved_overwrite_of_a_tracked_slot_does_not_drop_the_call_edge() {
    let source = replace_once(
        HEALTHY,
        "reader = new Alternate { offset: 20 };",
        "reader = get_reader();",
    );
    let source = format!("{source}\nfn get_reader() -> Reader {{ return new Late {{ offset: 70 }}; }}");
    rejects(&source);
}
