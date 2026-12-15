use super::super::*;
use crate::driver::build_sources;
use std::sync::Arc;

const BASE: &str = r#"
interface Reader { fn get(enabled: bool) -> int32; }
class Calm implements Reader {
    n: int32;
    fn get(enabled: bool) -> int32 { return self.n; }
}
class NeedsLater implements Reader {
    n: int32;
    fn get(enabled: bool) -> int32 {
        if (enabled) { return later.n; }
        return self.n;
    }
}
class Data { n: int32; }
var current: Reader = new Calm { n: 15 };

fn number() -> int32 { return 21; }
fn warm() -> bool {
    // WARM_BODY
}
let gate = warm();
fn inspect() -> int32 {
    current = new NeedsLater { n: number() };
    return current.get(gate);
}
let result = inspect();
let later = new Data { n: 30 };
fn main() {}
"#;

const START: i64 = 2_147_483_648;

fn checked(source: &str) -> Arc<CheckedProject> {
    // The checker alone consumes these textual fixtures.
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

fn proving(body: &str) -> String {
    BASE.replace("// WARM_BODY", body)
}

fn toggle(start: i64, end: i64) -> String {
    proving(&format!(
        "var enabled = false;
         let cursor = true;
         for cursor in {start}..{end} {{
             let index: int64 = cursor;
             if (enabled) {{ enabled = false; }} else {{ enabled = true; }}
         }}
         if (cursor) {{ return enabled; }}
         return true;"
    ))
}

fn legible(trace: &Prefix<'_, '_>, project: &CheckedProject, flips: impl Iterator<Item = bool>) {
    let warm = format!("m{}::warm", project.entry);
    let chosen = format!("m{}::NeedsLater::get", project.entry);
    let expected: Vec<_> = flips.map(|value| (warm.clone(), value))
        .chain([(chosen, false)]).collect();
    assert_eq!(trace.visits, expected);
}

fn check_normal(project: &CheckedProject, flips: impl Iterator<Item = bool>) {
    let ranks = project.globals_in_initialization_order().enumerate()
        .map(|(rank, slot)| (slot.key.as_str(), rank)).collect();
    let mut proof = Prefix::new(project, &ranks);
    for (rank, slot) in project.globals_in_initialization_order().enumerate() {
        assert!(proof.advance(slot, rank).is_none());
        if slot.name == "gate" {
            assert!(matches!(proof.committed.get(slot.key.as_str()), Some(Value::Bool(false))));
        }
        if slot.name == "result" {
            assert!(proof.closed);
            assert!(matches!(proof.committed.get(slot.key.as_str()), Some(Value::Integer)));
            let current = format!("m{}::current", project.entry);
            assert!(matches!(proof.committed.get(current.as_str()),
                Some(Value::Class(class)) if class.name == "NeedsLater"));
            break;
        }
    }
    legible(&proof, project, flips);
}

#[test]
fn exact_empty_small_and_limit_ranges_preserve_the_later_nominal_proof() {
    // These literal pairs have checked i64 width. A plain 0..2 is i32.
    for (start, end, iterations) in [
        (START, START, 0), (START + 1, START, 0), (START, START + 2, 2), (START, START + 8, 8),
        (i64::MAX - 2, i64::MAX, 2),
    ] {
        let source = toggle(start, end);
        let project = checked(&source);
        // Body conditions record exactly how many times they were reached.
        // The final true is the original outer Boolean cursor, not the index.
        check_normal(&project, (0..iterations).map(|i| i % 2 == 1).chain([true]));
    }
}

#[test]
fn return_inside_a_range_exits_the_function_before_the_next_iteration() {
    let source = proving(&format!(
        "for cursor in {START}..{} {{
             if (false) {{ return true; }}
             return false;
         }}
         if (true) {{ return true; }}
         return false;",
        START + 2
    ));
    check_normal(&checked(&source), [false].into_iter());
}

#[test]
fn an_odd_completed_range_exposes_a_real_premature_read_at_the_root() {
    let source = toggle(START, START + 1);
    let errors = build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
    let [error] = errors.as_slice() else { panic!("expected one diagnostic: {errors:?}") };
    assert_eq!(error.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
    let span = error.span.unwrap();
    assert_eq!(span.start as usize, source.find("let result = ").unwrap() + "let result = ".len());
    assert_eq!(&source[span.start as usize..span.end as usize], "inspect()");
    assert!(error.notes[0].starts_with("read in `NeedsLater.get` at "));
    assert!(error.notes[1].starts_with("`later` has no valid default;"));

    let earlier = source.replace(
        "let result = inspect();\nlet later = new Data { n: 30 };",
        "let later = new Data { n: 30 };\nlet result = inspect();",
    );
    checked(&earlier);
}

#[test]
fn an_unproved_range_or_jump_does_not_publish_earlier_stores() {
    let inner_end = START + 5;
    let outer_end = START + 2;
    let cases = [
        format!("for i in {START}..{} {{ }} return false;", START + 9),
        "for i in 0..2 { } return false;".into(),
        format!("let stop: int64 = {outer_end}; for i in {START}..stop {{ }} return false;"),
        format!("for i in {START}..{outer_end} {{ break; }} return false;"),
        format!("for i in {START}..{outer_end} {{ continue; }} return false;"),
        format!("for i in {START}..{outer_end} {{ for j in {START}..{inner_end} {{ }} }} return false;"),
    ];
    for tail in cases {
        let source = proving(&format!("current = new NeedsLater {{ n: 99 }}; {tail}"));
        let project = checked(&source);
        let ranks = project.globals_in_initialization_order().enumerate()
            .map(|(rank, slot)| (slot.key.as_str(), rank)).collect();
        let mut proof = Prefix::new(&project, &ranks);
        let mut checked_first_failure = false;
        for (rank, slot) in project.globals_in_initialization_order().enumerate() {
            assert!(proof.advance(slot, rank).is_none());
            if slot.name == "gate" {
                assert!(!proof.closed, "{tail}");
                assert!(!proof.committed.contains_key(slot.key.as_str()), "{tail}");
                checked_first_failure = true;
            }
        }
        assert!(checked_first_failure);
        let key = format!("m{}::current", project.entry);
        assert!(matches!(proof.committed.get(key.as_str()),
            Some(Value::Class(class)) if class.name == "Calm"));
        let key = format!("m{}::result", project.entry);
        assert!(!proof.committed.contains_key(key.as_str()));
    }
}
