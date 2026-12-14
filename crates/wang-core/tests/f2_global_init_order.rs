use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Vm};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn self_and_forward_reads_of_required_globals_are_rejected_at_the_use() {
    for (source, read) in [
        ("let view: memview = view; fn main() {}", "view"),
        (
            "let a: memview = later; let later: memview = b\"\".View(); fn main() {}",
            "later",
        ),
    ] {
        let issues = checked(source).unwrap_err();
        assert_eq!(issues.len(), 1, "{issues:?}");
        let issue = &issues[0];
        assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
        let span = issue.span.unwrap();
        assert_eq!(&source[span.start as usize..span.end as usize], read);
        assert!(issue.notes[0].contains("has no valid default"));
    }
}

#[test]
fn calls_and_receivers_follow_the_checked_direct_operation_graph() {
    let source = r#"
class Reader {
    unused: int32;
    fn inspect() -> int32 {
        return later.Len();
    }
}
let reader = new Reader { unused: 0 };
let observed: int32 = wrapper(true);
let later: memview = b"wang".View();
fn wrapper(take_branch: bool) -> int32 {
    if (take_branch) { return one_more(1); }
    return 0;
}
fn one_more(depth: int32) -> int32 {
    if (depth > 0) { return one_more(depth - 1); }
    return reader.inspect();
}
fn main() {}
"#;
    let issues = checked(source).unwrap_err();
    assert_eq!(issues.len(), 1, "{issues:?}");
    let issue = &issues[0];
    assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
    let span = issue.span.unwrap();
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        "wrapper(true)"
    );
    assert!(issue
        .notes
        .iter()
        .any(|note| note.contains("Reader.inspect")));
    assert!(issue
        .notes
        .iter()
        .any(|note| note.contains("`later` has no valid default")));
}

#[test]
fn import_diamond_respects_the_project_loader_schedule_without_claiming_topology() {
    let loader = |first: &str, second: &str| {
        let entry = format!(
            "import \"{first}.wang\" as {first};              import \"{second}.wang\" as {second};              fn main() {{ Io.Println(right.observed_size()); }}"
        );
        build_sources(
            "main.wang",
            &[
                ("main.wang".into(), entry),
                (
                    "shared.wang".into(),
                    "pub let backing: memview = b\"wang\".View();                      pub fn size() -> int32 { return backing.Len(); }"
                        .into(),
                ),
                (
                    "left.wang".into(),
                    "import \"shared.wang\" as shared; pub fn alive() -> bool { return true; }"
                        .into(),
                ),
                (
                    "right.wang".into(),
                    "import \"shared.wang\" as shared;                      let observed: int32 = peek();                      fn peek() -> int32 { return shared.size(); }                      pub fn observed_size() -> int32 { return observed; }"
                        .into(),
                ),
            ],
        )
    };
    let issues = loader("left", "right").unwrap_err();
    let issue = &issues[0];
    assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
    assert!(issue.file.as_ref().unwrap().path.ends_with("right.wang"));
    assert!(issue.notes.iter().any(|note| note.contains("shared.wang")));
    let mut vm = Vm::new(BufferHost::new());
    vm.load(loader("right", "left").unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "4\n");
}

#[test]
fn existing_scalar_defaults_and_reachable_store_order_still_run() {
    let code = r#"
let numeric_snapshot: int = read_scalar();
var scalar: int = 7;
let ready: memview = b"abc".View();
let written: int32 = write_without_reading();
var later: memview = b"wang".View();
fn read_scalar() -> int {
    return scalar;
}
fn write_without_reading() -> int32 {
    later = b"ignored".View();
    if (false && later.Len() > 0) {
        return later.Len();
    }
    while (false) {
        return later.Len();
    }
    for unused in 2..2 {
        return later.Len();
    }
    if (!false) { return ready.Len(); }
    return later.Len();
}
fn main() {
    Io.Println(numeric_snapshot);
    Io.Println(scalar);
    Io.Println(written);
    Io.Println(later.Len());
}
"#;
    let program = checked(code).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "0\n7\n3\n4\n");
}

#[test]
fn a_local_named_like_a_later_global_is_not_a_global_read() {
    let program = checked(
        r#"
let early: int32 = helper();
let later: memview = b"wang".View();
fn helper() -> int32 {
    let later = b"safe".View();
    return later.Len();
}
fn main() { Io.Println(early); }
"#,
    )
    .unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "4\n");
}

#[test]
fn detached_body_is_later_but_its_evaluated_argument_is_not() {
    let program = r#"
let kickoff: int32 = setup();
let later: memview = b"wang".View();
fn worker(n: int32) { Io.Println(later.Len() + n); }
fn setup() -> int32 {
    wang func worker(1);
    return 1;
}
fn main() {}
"#;
    checked(program).unwrap();
    let invalid = program.replace("worker(1)", "worker(later.Len())");
    let issues = checked(&invalid).unwrap_err();
    assert_eq!(issues[0].code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
}
