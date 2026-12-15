//! In-memory checking only. Rejected source is never executed.
use wang_core::driver::build_sources;

const BASE: &str = include_str!("../../../tests/f2-global-interface-read.test.wang");

fn project(before_view: &str) -> String {
    let anchor = "let early = ready.sample(2);";
    assert_eq!(BASE.matches(anchor).count(), 1);
    BASE.replace(anchor, &format!("{before_view}\n{anchor}"))
}

fn accepts(before_view: &str) {
    build_sources("main.wang", &[("main.wang".into(), project(before_view))])
        .expect("no proven premature read");
}

fn rejects(before_view: &str, reader: &str, slot: &str) {
    let source = project(before_view);
    let files = [("main.wang".into(), source.clone())];
    let errors = build_sources("main.wang", &files).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    let issue = &errors[0];
    assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"), "{issue:?}");
    let span = issue.span.unwrap();
    assert_eq!(&source[span.start as usize..span.end as usize], "inspect()");
    assert!(issue.notes[0].contains(&format!("read in `{reader}` at ")));
    assert!(issue.notes[1].contains(&format!("`{slot}` has no valid default")));
}

#[test]
fn actual_store_and_selector_determine_the_read() {
    rejects(
        "var current: Reader = ready;
         fn inspect() -> int32 {
             current = new Deferred { bias: 5 };
             return current.sample(2);
         }
         let result = inspect();",
        "Deferred.sample",
        "later",
    );
    rejects(
        "var current: Reader = replica;
         fn inspect() -> int32 {
             current = new Eager { bias: 10 };
             return current.width();
         }
         let result = inspect();",
        "Eager.width",
        "later",
    );
}

#[test]
fn receiver_read_still_precedes_the_selected_method() {
    rejects(
        "let result = inspect();
         var current: Reader = ready;
         fn inspect() -> int32 {
             current = new Deferred { bias: 5 };
             return current.sample(2);
         }",
        "inspect",
        "current",
    );
}

#[test]
fn safe_rebinding_and_an_independent_slot_keep_their_own_targets() {
    accepts(
        "var current: Reader = replica;
         fn inspect() -> int32 {
             current = new Eager { bias: 10 };
             return current.sample(2);
         }
         let result = inspect();
         fn reset() -> int32 { current = new Deferred { bias: 5 }; return 1; }
         let changed = reset();
         let width = current.width();",
    );
    accepts(
        "var current: Reader = ready;
         var other: Reader = ready;
         fn inspect() -> int32 {
             current = new Deferred { bias: 5 };
             return other.sample(2);
         }
         let result = inspect();",
    );
}

#[test]
fn lexical_shadow_and_short_circuit_do_not_publish_a_store_edge() {
    accepts(
        "var current: Reader = replica;
         fn inspect() -> int32 {
             var current: Reader = ready;
             current = new Eager { bias: 10 };
             return current.sample(2);
         }
         let result = inspect();",
    );
    accepts(
        "var current: Reader = ready;
         fn inspect() -> int32 {
             current = new Deferred { bias: 5 };
             return current.sample(2);
         }
         let skipped = false && inspect() > 0;",
    );
}

#[test]
fn opaque_prefix_field_or_argument_ends_the_proof() {
    // The gate is false, so these are healthy programs. The readiness scan
    // cannot fold a global condition: selecting this method without proof
    // would diagnose its guarded read of the later view.
    for (gate, field, argument) in [
        ("quiet()", "5", "2"),
        ("false", "number()", "2"),
        ("false", "5", "number()"),
    ] {
        accepts(&format!(
            "fn quiet() -> bool {{ return false; }}
             fn number() -> int32 {{ return 2; }}
             let gate = {gate};
             class Conditional implements Reader {{
                 bias: int32;
                 fn sample(offset: int32) -> int32 {{
                     if (gate) {{ return later.Len(); }}
                     return self.bias + offset;
                 }}
                 fn width() -> int32 {{ return self.bias; }}
             }}
             var current: Reader = ready;
             fn inspect() -> int32 {{
                 current = new Conditional {{ bias: {field} }};
                 return current.sample({argument});
             }}
             let result = inspect();"
        ));
    }
}
