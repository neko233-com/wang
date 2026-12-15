//! These tests only check textual fixtures. None loads or executes a program.
use wang_core::{driver::build_sources, Diagnostic};

#[path = "support/cold_nominal_gate.rs"]
mod cases;

const ORIGINAL: &str = include_str!("../../../tests/f2-global-interface-read.test.wang");

fn order(source: &str, issues: Vec<Diagnostic>, reader: &str, required: &str) {
    assert_eq!(issues.len(), 1, "{issues:?}");
    let issue = &issues[0];
    assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"), "{issue:?}");
    let span = issue.span.unwrap();
    assert_eq!(span.start as usize, source.find("let result = ").unwrap() + "let result = ".len());
    assert_eq!(&source[span.start as usize..span.end as usize], "inspect()");
    assert!(issue.notes[0].starts_with(&format!("read in `{reader}` at ")), "{issue:?}");
    assert!(issue.notes[1].starts_with(&format!("`{required}` has no valid default;")), "{issue:?}");
}

#[test]
fn the_existing_three_normal_forms_reject_the_true_gate() {
    for (gate, field, argument) in cases::FORMS {
        let setup = match gate {
            "quiet()" => cases::setup(gate, field, argument).replace("return false;", "return true;"),
            _ => cases::setup("true", field, argument),
        };
        let source = cases::insert(ORIGINAL, &setup);
        let issues = build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
        order(&source, issues, "Conditional.sample", "later");
    }
}

const TWO_FLAGS: &str = r#"
import "calm.wang" as a;
import "loud.wang" as b;
interface Readable { fn get() -> int32; }
class Leaf implements Readable {
    n: int32;
    fn get() -> int32 {
        if (a.Gate) { return later.n; }
        return self.n;
    }
}
class Number { n: int32; }
var current: Readable = new Leaf { n: 5 };
let result = inspect();
let later = new Number { n: 7 };
fn value() -> int32 { return 6; }
fn inspect() -> int32 { current = new Leaf { n: value() }; return current.get(); }
fn main() {}
"#;

fn flags(source: &str) -> Result<std::sync::Arc<wang_core::CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[
        ("main.wang".into(), source.into()),
        ("calm.wang".into(), "pub let Gate = false;".into()),
        ("loud.wang".into(), "pub let Gate = true;".into()),
    ])
}

#[test]
fn qualified_bool_identity_and_ready_rank_are_independent() {
    flags(TWO_FLAGS).unwrap();
    let true_gate = TWO_FLAGS.replace("if (a.Gate)", "if (b.Gate)");
    // Deliberately not an adjacency witness; the two roots use qualified facts.
    order(&true_gate, flags(&true_gate).unwrap_err(), "Leaf.get", "later");
    let ready = true_gate.replace(
        "let result = inspect();\nlet later = new Number { n: 7 };",
        "let later = new Number { n: 7 };\nlet result = inspect();",
    );
    flags(&ready).unwrap();
}
