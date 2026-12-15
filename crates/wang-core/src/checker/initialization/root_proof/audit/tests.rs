use super::*;
use crate::driver::build_sources;
use std::sync::Arc;

// The existing scanner has no fixed receiver: inspect takes an argument and
// reaches a non-adjacent dispatch of a mutable, already initialized slot.
const CALM: &str = r#"
interface Reader { fn sample(enabled: bool) -> int32; }
class NeedsLater implements Reader {
    n: int32;
    fn sample(enabled: bool) -> int32 {
        if (enabled) { return later.n; }
        return self.n;
    }
}
class Stable implements Reader {
    n: int32;
    fn sample(enabled: bool) -> int32 {
        if (enabled) { return self.n; }
        return later.n;
    }
}
class Data { n: int32; }
var current: Reader = new Stable { n: 30 };
fn inspect(seed: int32) -> int32 {
    var use_later = false;
    if (seed < 7) {
        current = new NeedsLater { n: 14 };
        use_later = false;
    } else {
        current = new Stable { n: 25 };
        use_later = true;
    }
    return current.sample(use_later);
}
let result = inspect(6);
let later = new Data { n: 32 };
fn main() {}
"#;

fn checked(source: &str) -> Arc<CheckedProject> {
    // Static only, including the counterfactual read/unknown controls.
    // The private audit is not a mutation to normal checker acceptance.
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

fn target(project: &CheckedProject) -> String {
    format!("m{}::result", project.entry)
}

fn class(stores: &Stores<'_>, key: &str) -> String {
    let Some(Value::Class(class)) = stores.get(key) else { panic!("missing nominal fact") };
    class.key.clone()
}

fn text(source: &str, span: Span) -> &str {
    &source[span.start as usize..span.end as usize]
}

fn check_choice(project: &CheckedProject, source: &str, rows: &[Row<'_>]) {
    assert_eq!(rows.len(), 2);
    let first = rows[0].choice.expect("first arm");
    let second = rows[1].choice.expect("second arm");
    assert!(first.site == second.site);
    assert!(first.taken && !second.taken);
    assert_eq!(first.site.function, format!("m{}::inspect", project.entry));
    assert_eq!(text(source, first.site.span), "seed < 7");
    assert!(matches!(project.resolutions.get(first.site.id as usize), Some(Res::Compute { .. })));
    assert_eq!(rows[0].calls[0].id, rows[1].calls[0].id);
    assert!(matches!(project.resolutions.get(rows[0].calls[0].id as usize),
        Some(Res::InterfaceMethod { method, .. }) if method == "sample"));
}

fn call(project: &CheckedProject, row: &Row<'_>, class: &str, flag: bool) {
    let [call] = row.calls.as_slice() else { panic!("expected exactly one method dispatch") };
    let expected = format!("m{}::{class}", project.entry);
    assert_eq!(call.receiver, expected);
    assert_eq!(call.function, format!("{expected}::sample"));
    assert_eq!(call.bool_args, [(0, flag)]);
}

#[test]
fn two_correlated_normal_rows_have_no_cross_product() {
    let project = checked(CALM);
    let key = target(&project);
    let current = format!("m{}::current", project.entry);
    let audit = at_root(&project, &key, |prefix, slot, rank| {
        let before = class(&prefix.committed, &current);
        let result = inspect(prefix, slot, rank);
        assert_eq!(class(&prefix.committed, &current), before);
        assert!(!prefix.committed.contains_key(key.as_str()));
        result
    }).unwrap();
    let Audit::Ready(rows) = audit else { panic!("both rows must prove normal readiness") };
    check_choice(&project, CALM, &rows);
    call(&project, &rows[0], "NeedsLater", false);
    call(&project, &rows[1], "Stable", true);
    for (row, name) in rows.iter().zip(["NeedsLater", "Stable"]) {
        let End::Normal { result: Value::Integer, stores } = &row.end
        else { panic!("normal expression and its staged stores") };
        assert_eq!(stores.len(), 1);
        assert_eq!(class(stores, &current), format!("m{}::{name}", project.entry));
    }
}

#[test]
fn one_changed_arm_reports_a_may_read_at_the_root_and_respects_rank() {
    let source = CALM.replace("\n        use_later = false;", "\n        use_later = true;");
    let project = checked(&source);
    let Audit::Read(rows) =
        at_root(&project, &target(&project), inspect).unwrap()
    else { panic!("the private audit must observe the first arm's premature read") };
    check_choice(&project, &source, &rows);
    call(&project, &rows[0], "NeedsLater", true);
    call(&project, &rows[1], "Stable", true);
    let End::Read((read, root, Some(reader))) = &rows[0].end
    else { panic!("the speculative row must retain the actual method and both spans") };
    assert!(rows[0].choice.unwrap().taken);
    assert_eq!(reader.key, format!("m{}::NeedsLater::sample", project.entry));
    assert_eq!(read.global.key, format!("m{}::later", project.entry));
    assert_eq!(text(&source, *root), "inspect(6)");
    assert_eq!(text(&source, read.span), "later");
    assert!(matches!(&rows[1].end, End::Normal { .. }));

    let earlier = source.replace(
        "let result = inspect(6);\nlet later = new Data { n: 32 };",
        "let later = new Data { n: 32 };\nlet result = inspect(6);",
    );
    let project = checked(&earlier);
    let Audit::Ready(rows) = at_root(&project, &target(&project), inspect).unwrap()
    else { panic!("an actually earlier declaration is ready on both paths") };
    check_choice(&project, &earlier, &rows);
    call(&project, &rows[0], "NeedsLater", true);
    call(&project, &rows[1], "Stable", true);
}

#[test]
fn an_incomplete_path_discards_the_other_rows_without_committing() {
    for extra in [
        // A finite ordinary loop not interpreted by the private audit.
        "var once = true; while (once) { once = false; }",
        // A second abstract condition cannot receive another permit.
        "if (seed < 8) { return current.sample(use_later); }",
    ] {
        let source = CALM.replace(
            "\n        use_later = true;\n    }",
            &format!("\n        use_later = true;\n        {extra}\n    }}"),
        );
        let project = checked(&source);
        let key = target(&project);
        let current = format!("m{}::current", project.entry);
        at_root(&project, &key, |prefix, slot, rank| {
            let before = class(&prefix.committed, &current);
            let prior_len = prefix.committed.len();
            let Attempt::Split(site) = attempt(prefix, slot, rank, None)
            else { panic!("the first condition itself is still proved total") };
            let Attempt::Done(row) = attempt(prefix, slot, rank, Some(Decision { site, taken: true }))
            else { panic!("the unaffected arm proves normal") };
            call(&project, &row, "NeedsLater", false);
            assert!(matches!(attempt(prefix, slot, rank, Some(Decision { site, taken: false })),
                Attempt::Unknown));
            assert!(matches!(inspect(prefix, slot, rank), Audit::Unknown));
            assert_eq!(prefix.committed.len(), prior_len);
            assert_eq!(class(&prefix.committed, &current), before);
            assert!(!prefix.committed.contains_key(key.as_str()));
        }).unwrap();
    }
}
