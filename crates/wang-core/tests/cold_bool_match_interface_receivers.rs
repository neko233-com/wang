//! Cold checker controls and one fully initialized dispatch program.
use std::sync::Arc;
use wang_core::driver::build_sources;
use wang_core::{CheckedProject, Diagnostic};

const SOURCE: &str = include_str!("../../../tests/fixtures/cold-bool-match-interface.wang");

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn replace_once(source: &str, before: &str, after: &str) -> String {
    assert_eq!(source.matches(before).count(), 1, "{before}");
    source.replacen(before, after, 1)
}

fn rejects(source: &str, reader: &str) {
    let issues = check(source).unwrap_err();
    assert_eq!(issues.len(), 1, "{issues:?}");
    let issue = &issues[0];
    assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
    let span = issue.span.unwrap();
    let trigger = "select_reader(ready.Len() > 0)";
    assert_eq!(span.start as usize, source.find(trigger).unwrap());
    assert_eq!(&source[span.start as usize..span.end as usize], trigger);
    assert!(issue.notes[0].contains(&format!("read in `{reader}` at ")));
    assert!(issue.notes[1].contains("`later` has no valid default"));
}

#[test]
fn cold_bool_match_receiver_accepts_two_ready_nominal_classes() {
    check(SOURCE).unwrap();
    let wildcard = replace_once(SOURCE, "false =>", "_ =>");
    check(&wildcard).unwrap();
}

#[test]
fn cold_bool_match_receiver_tracks_either_reaching_nominal_arm() {
    for arm in ["new Early { bias: 10 }", "new Alternate { bias: 20 }"] {
        rejects(&replace_once(SOURCE, arm, "new Deferred { bias: 50 }"), "Deferred.sample");
    }
    let wildcard = replace_once(SOURCE, "false => new Alternate", "_ => new Deferred");
    rejects(&wildcard, "Deferred.sample");
}

#[test]
fn cold_bool_match_receiver_ignores_only_the_proven_unreachable_arm() {
    let deferred = replace_once(SOURCE, "new Alternate { bias: 20 }", "new Deferred { bias: 50 }");
    let known_true = replace_once(&deferred, "match (prefer)", "match (!false)");
    check(&known_true).unwrap();
    let known_false = replace_once(&deferred, "match (prefer)", "match (false)");
    rejects(&known_false, "Deferred.sample");
}

#[test]
fn cold_bool_match_receiver_preserves_subject_reads() {
    let deferred = replace_once(SOURCE, "new Alternate { bias: 20 }", "new Deferred { bias: 50 }");
    let source = replace_once(&deferred, "match (prefer)", "match (later.Len() > 0)");
    // If both are present, the actual subject read takes precedence over
    // the selected method's read in the cold dependency diagnostic.
    rejects(&source, "select_reader");
}


const GUARDED: &str = include_str!("../../../tests/fixtures/cold-guarded-interface-receiver.wang");
const GUARDED_CALL: &str = "select_guarded_reader(ready.Len() > 0, ready.Len() == 3)";

#[test]
fn cold_guarded_interface_dispatch_keeps_the_exact_checked_method_and_selected_class() {
    use wang_core::{ast::Stmt, checker::Res, BufferHost, Vm};
    let project = check(GUARDED).unwrap();
    let worker = &project.functions["m0::select_guarded_reader"];
    let statements = &worker.body.as_ref().unwrap().stmts;
    let Stmt::Return { value: Some(call), .. } = &statements[1] else {
        panic!("fixture must return its interface call directly");
    };
    assert!(matches!(&project.resolutions[call.id as usize],
        Res::InterfaceMethod { interface, method } if interface == "m0::Reader" && method == "sample"));
    for class in ["Guarded", "Fallback", "Opposite", "Deferred"] {
        let key = format!("m0::{class}");
        let [interface] = project.structs[&key].implements.as_slice() else { panic!("one checked interface"); };
        assert_eq!(interface, "m0::Reader");
        assert!(project.functions.contains_key(&format!("{key}::sample")));
    }
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "13\n26\n39\n");
}

#[test]
fn cold_guarded_interface_proof_keeps_both_guard_outcomes_and_effect_order() {
    let denies = |source: &str, expected_read: &str| {
        let issues = check(source).unwrap_err();
        assert_eq!(issues.len(), 1, "{issues:?}");
        let issue = &issues[0];
        assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
        let span = issue.span.unwrap();
        assert_eq!(&source[span.start as usize..span.end as usize], GUARDED_CALL);
        assert_eq!(span.start as usize, source.find(GUARDED_CALL).unwrap());
        assert!(issue.notes[0].contains(&format!("read in `{expected_read}` at ")), "{issues:?}");
        assert!(issue.notes[1].contains("`later` has no valid default"), "{issues:?}");
    };
    let guarded = replace_once(GUARDED, "new Guarded { bias: 10 }", "new Deferred { bias: 10 }");
    let fallback = replace_once(GUARDED, "new Fallback { bias: 20 }", "new Deferred { bias: 20 }");
    let opposite = replace_once(GUARDED, "new Opposite { bias: 30 }", "new Deferred { bias: 30 }");
    for variant in [&guarded, &fallback, &opposite] {
        denies(variant, "Deferred.sample");
    }
    check(&replace_once(&guarded, "true if (gate)", "true if (false)")).unwrap();
    check(&replace_once(&fallback, "true if (gate)", "true if (!false)")).unwrap();
    check(&replace_once(&opposite, "match (prefer)", "match (true)")).unwrap();

    let early_guard_read = replace_once(&guarded, "true if (gate)", "true if (later.Len() > 0)");
    denies(&early_guard_read, "select_guarded_reader");
}
