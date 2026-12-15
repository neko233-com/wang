//! Pure source checking only: rejected initializers must never be evaluated.
use wang_core::{driver::build_sources, Diagnostic};

const HEALTHY: &str = include_str!("../../../tests/f2-global-interface-read.test.wang");

fn order_error(source: &str, at: &str) -> Diagnostic {
    let mut issues =
        build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
    assert_eq!(issues.len(), 1, "{issues:?}");
    let issue = issues.pop().unwrap();
    assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
    let span = issue.span.unwrap();
    assert_eq!(&source[span.start as usize..span.end as usize], at);
    issue
}

#[test]
fn only_the_selected_implementation_is_reached_before_the_view() {
    build_sources("main.wang", &[("main.wang".into(), HEALTHY.into())])
        .expect("the early receiver never reads later");
    let switched = HEALTHY.replace("new Eager { bias: 10 }", "new Deferred { bias: 10 }");
    let issue = order_error(&switched, "ready.sample(2)");
    assert!(issue.notes[0].contains("read in `Deferred.sample` at "));
    assert!(issue.notes[1].contains("`later` has no valid default"));
}

#[test]
fn stable_alias_chain_reaches_the_actual_reader_through_a_helper() {
    let source = HEALTHY.replace(
        "let early = ready.sample(2);",
        "fn inspect() -> int32 { return replica.sample(2); }\nlet early = inspect();",
    );
    let issue = order_error(&source, "inspect()");
    assert!(issue.notes[0].contains("read in `Deferred.sample` at "));
    assert!(issue.notes[1].contains("`later` has no valid default"));
}

#[test]
fn operands_still_win_before_reading_inside_the_implementation() {
    let argument = HEALTHY.replace(
        "let early = ready.sample(2);",
        "let early = replica.sample(input.Len());\nlet input: memview = b\"x\".View();",
    );
    let issue = order_error(&argument, "input");
    assert!(issue.notes[0].contains("`input` has no valid default"));

    let receiver = HEALTHY.replace(
        "let early = ready.sample(2);",
        "let early = future.sample(1);\nlet future: Reader = replica;",
    );
    let issue = order_error(&receiver, "future");
    assert!(issue.notes[0].contains("`future` has no valid default"));
}

#[test]
fn qualified_globals_skipped_calls_and_rebound_receivers_are_not_other_edges() {
    let source = r#"
import "peer.wang" as peer;
interface Reader { fn sample() -> int32; }
class Deferred implements Reader {
    bias: int32;
    fn sample() -> int32 { return self.bias + later.Len(); }
}
let selected: Reader = new Deferred { bias: 0 };
let replica = peer.selected;
let early = replica.sample();
let skipped = false && selected.sample() > 0;
var current: Reader = selected;
let reset = choose();
let later: memview = b"ab".View();
class Eager implements Reader {
    bias: int32;
    fn sample() -> int32 { return self.bias; }
}
fn choose() -> int32 {
    current = new Eager { bias: 10 };
    return current.sample();
}
fn main() {}
"#;
    let peer = r#"
pub interface Reader { fn sample() -> int32; }
class Deferred implements Reader {
    bias: int32;
    fn sample() -> int32 { return self.bias; }
}
pub let selected: Reader = new Deferred { bias: 10 };
"#;
    build_sources(
        "main.wang",
        &[
            ("main.wang".into(), source.into()),
            ("peer.wang".into(), peer.into()),
        ],
    )
    .expect("same short names, skipped dispatch and a mutable binding do not prove the local class");
}
