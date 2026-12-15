//! Test only the checker. No Wang program is executed in this test target.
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
