//! Only the fully initialized Count/Map program is loaded in the VM.
use std::sync::Arc;
use wang_core::driver::build_sources;
use wang_core::{BufferHost, CheckedProject, Diagnostic, Vm};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn order(source: &str, reader: &str, slot: &str) {
    let issues = check(source).unwrap_err();
    assert_eq!(issues.len(), 1, "{issues:?}");
    let issue = &issues[0];
    assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
    let span = issue.span.unwrap();
    assert_eq!(span.start as usize, source.find("probe()").unwrap());
    assert_eq!(&source[span.start as usize..span.end as usize], "probe()");
    assert!(issue.notes[0].starts_with(&format!("read in `{reader}` at ")), "{issue:?}");
    assert!(issue.notes[1].starts_with(&format!("`{slot}` has no valid default;")), "{issue:?}");
}

#[test]
fn ready_source_callbacks_drive_count_and_map() {
    let main = r#"
import "predicates.wang" as p;
let count_ref = p.Counter;
let map_ref = translate;
let frozen = map_ref;
let observed = count_rows();
let mapped = map_rows();

fn count_rows() -> int32 {
    let contents: List<int32> = [1, 2, 3];
    let rows: ReadOnlyList<int32> = contents;
    let copy = count_ref;
    return rows.Count(copy);
}

fn translate(value: int32) -> int32 { return value + 1; }

fn map_rows() -> int32 {
    let rows: List<int32> = [9, 40];
    let projected = rows.Map(frozen);
    return projected.Get(1);
}

fn main() {
    Io.Println(observed);
    Io.Println(mapped);
}
"#;
    let predicates = r#"
let minimum: memview = b"x".View();
let local = accepts;
pub let Counter = local;
fn accepts(value: int32) -> bool { return value > minimum.Len(); }
"#;
    let project = build_sources("main.wang", &[
        ("main.wang".into(), main.into()),
        ("predicates.wang".into(), predicates.into()),
    ]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "2\n41\n");
}

#[test]
fn invoking_an_earlier_global_alias_exposes_the_actual_reader() {
    for (ret, result, query) in [
        ("bool", "later.Len() > item", "return rows.Count(copy);"),
        ("int32", "later.Len() + item", "let mapped = rows.Map(copy); return mapped.Get(0);"),
    ] {
        let source = format!(r#"
let registered = reader;
let selection = registered;
let observed = probe();
let later: memview = b"ready".View();
fn reader(item: int32) -> {ret} {{ return {result}; }}
fn probe() -> int32 {{
    let rows: List<int32> = [1, 2];
    let copy = selection;
    {query}
}}
fn main() {{}}
"#);
        order(&source, "reader", "later");
    }
}

#[test]
fn unready_callback_operand_wins_before_its_body() {
    let source = r#"
let observed = probe();
let registered = reader;
let later: memview = b"ready".View();
fn reader(item: any) -> bool { return later.Len() > 0; }
fn probe() -> int32 {
    let rows: List<int32> = [1, 2];
    return rows.Count(registered);
}
fn main() {}
"#;
    order(source, "probe", "registered");
    // No callback runs for this receiver, but its argument must still load.
    order(&source.replace("rows.Count(registered)", "List.New().Count(registered)"), "probe", "registered");
}

#[test]
fn holding_the_value_and_proven_no_invoke_do_not_add_an_edge() {
    check(r#"
let registered = reader;
let observed = probe();
let later: memview = b"ready".View();
fn reader(item: any) -> bool { return later.Len() > 0; }
fn probe() -> int32 {
    let copy = registered;
    let ignored = List.New().Count(copy);
    let rows: List<int32> = [1, 2];
    if (false && rows.Any(copy)) { return 0; }
    return rows.Count();
}
fn main() {}
"#).unwrap();
}

#[test]
fn an_unproven_mutable_source_keeps_its_existing_acceptance_boundary() {
    check(r#"
var selected = reader;
let observed = probe();
let later: memview = b"ready".View();
fn reader(item: int32) -> bool { return later.Len() > item; }
fn safe(item: int32) -> bool { return item > 0; }
fn probe() -> int32 {
    selected = safe;
    let rows: List<int32> = [1, 2];
    let copy = selected;
    return rows.Count(copy);
}
fn main() {}
"#).unwrap();
}
