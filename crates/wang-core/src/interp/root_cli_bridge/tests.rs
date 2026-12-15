use std::path::PathBuf;

use super::*;
use crate::driver::{build_sources, Build};
use crate::wanglib::{encode_for, open_bytes, ABI_VERSION};

const ERROR: &str = r#"
fn stop() { Assert(false); }
fn main() {
    let delay: int32 = 5000;
    let timer = Task.AfterMs(delay);
    Assert(!timer.IsDone());
    stop();
}
"#;

const HEALTHY: &str = r#"
fn main(args: [string]) -> int32 {
    let immediately: int32 = 0;
    let done = Task.AfterMs(immediately);
    Assert(done.Join());
    Task.AfterMs(immediately);
    if (args[0] == "zero") { return 0; }
    AssertEq(args[0], "nonzero");
    return 37;
}
"#;

const FALLBACK: &str = r#"
var loads: int64 = 0;
fn start() -> Task {
    loads += 1;
    let immediately: int32 = 0;
    return Task.AfterMs(immediately);
}
let early: Task = start();
fn main(args: [string]) -> int32 {
    Assert(early.Join());
    AssertEq(loads, 1);
    AssertEq(args[0], "unchanged");
    return 23;
}
"#;

fn source(text: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap()
}

fn policy(program: &CheckedProject) -> BTreeSet<String> {
    program.referenced_capabilities().map(str::to_owned).collect()
}

fn cold(program: &Arc<CheckedProject>) -> Arc<CheckedProject> {
    assert_eq!(ABI_VERSION, 2);
    let mut build = Build::from_checked(program.clone(), PathBuf::from("."), "fresh-cli", "1.0.0");
    build.allowed_modules = Some(policy(program));
    let bytes = encode_for(&build, "server").unwrap();
    let rebuilt = open_bytes(&bytes).unwrap().program;
    assert!(!Arc::ptr_eq(program, &rebuilt));
    rebuilt
}

fn armed<'p>(project: &'p Arc<CheckedProject>, allowed: Option<&BTreeSet<String>>) -> Root<'p, &'p FnDef> {
    let vm = load_fresh(project, allowed, vec![]).unwrap();
    match (FreshCli { vm, project }).arm() {
        Ok(armed) => armed,
        Err(_) => panic!("expected this independently checked entry to arm"),
    }
}

fn checked_error(outcome: &Result<Value, RuntimeError>, project: &CheckedProject) -> Diagnostic {
    let first = outcome.as_ref().unwrap_err().diagnostic(project);
    let file = first.file.as_ref().unwrap();
    let span = first.span.unwrap();
    assert_eq!(first.message, "runtime error: assertion failed");
    assert_eq!(&file.text[span.start as usize..span.end as usize], "Assert(false);");
    assert_eq!(first.notes.len(), 2);
    assert!(first.notes[0].starts_with("in `stop`"));
    assert!(first.notes[1].starts_with("in `main`"));
    first
}

fn assert_first(found: &Diagnostic, original: &Diagnostic) {
    assert_eq!(found.severity, original.severity);
    assert_eq!(found.message, original.message);
    assert_eq!(found.code, original.code);
    assert_eq!(found.span, original.span);
    assert_eq!(found.notes, original.notes);
    assert!(Arc::ptr_eq(found.file.as_ref().unwrap(), original.file.as_ref().unwrap()));
}

#[test]
fn checked_source_and_rebuilt_abi2_preserve_the_first_error_on_scoped_close() {
    let live = source(ERROR);
    let rebuilt = cold(&live);
    let live_proof = Eligibility::prove(&live).unwrap();
    let cold_entry = Vm::<StdHost>::run_entry(&rebuilt).unwrap();
    assert!(!live_proof.matches(&rebuilt, cold_entry));
    assert!(Eligibility::prove(&rebuilt).unwrap().matches(&rebuilt, cold_entry));

    let root = armed(&live, Some(&policy(&live))).invoke();
    let original = checked_error(&root.state, &live);
    let Err(FreshCliFailure::Run(diagnostics)) = root.finish(ROOT_ERROR_GRACE) else {
        panic!("an owned source error must remain an error");
    };
    assert_eq!(diagnostics.len(), 1);
    assert_first(&diagnostics[0], &original);

    // The archive already checked its baked policy in open_bytes(), just
    // like the text/JSON CLI archive loaders. No source proof or VM is reused.
    let root = armed(&rebuilt, None).invoke();
    let original = checked_error(&root.state, &rebuilt);
    // Capture only the real timer's retirement tail. The fence is registered
    // after main, so it cannot create work or alter eligibility.
    let probe = root.vm.scheduler.as_ref().unwrap().queue().probe_deadline_retirement();
    let Err(FreshCliFailure::Run(diagnostics)) = root.finish(Duration::ZERO) else {
        panic!("timeout must not make this invocation successful");
    };
    assert_eq!(diagnostics.len(), 2);
    assert_first(&diagnostics[0], &original);
    assert_eq!(diagnostics[1].code.as_deref(), Some("E_ROOT_DRAIN_TIMEOUT"));
    let wait = Duration::from_secs(5);
    assert_eq!(probe.terminal.recv_timeout(wait).unwrap(), 1);
    probe.release.send(()).unwrap();
    assert_eq!(probe.retired.recv_timeout(wait).unwrap(), 0);
}

#[test]
fn fresh_success_and_pre_authority_fallback_keep_old_load_and_exit_semantics() {
    let good = source(HEALTHY);
    assert!(Eligibility::prove(&good).is_ok());
    assert_eq!(Vm::run_fresh_cli(good.clone(), Some(&policy(&good)), vec!["nonzero".into()]).unwrap(), 37);
    assert_eq!(Vm::run_fresh_cli(cold(&good), None, vec!["zero".into()]).unwrap(), 0);

    // Valid cold initialization may itself start a timer. This is not
    // adopted into an ownership domain, and main sees the original loaded
    // globals and arguments. The fallback must not load another generation.
    let ordinary = cold(&source(FALLBACK));
    assert_eq!(
        Eligibility::prove(&ordinary).err(),
        Some(super::super::root_eligibility::Declined::UnownedProducer),
    );
    assert_eq!(Vm::run_fresh_cli(ordinary, None, vec!["unchanged".into()]).unwrap(), 23);

    // Legacy load/capability diagnostics win before reaching a missing main.
    // Only load preflight occurs; the initializer must not run.
    let library = source(r#"
        fn initialize() -> int64 {
            Io.Println("must not run");
            return 0;
        }
        let init = initialize();
    "#);
    let Err(FreshCliFailure::Load(diagnostics)) =
        Vm::run_fresh_cli(library, Some(&BTreeSet::new()), vec![])
    else {
        panic!("the old capability preflight must win over entry inspection");
    };
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code.as_deref(), Some("E_MODULE_DENIED"));
}

const JOIN_WITNESS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/ordinary-join-entry-witness.wang",
));

fn assert_join_witness(project: Arc<CheckedProject>, allowed: Option<&BTreeSet<String>>) {
    use crate::builtins::TaskOutcome;
    use crate::scheduler::ordinary_ownership::{Event, Origin, Route};
    use std::time::Instant;

    assert!(Eligibility::prove(&project).is_ok());
    let mut receipt = None;
    assert_eq!(Vm::<StdHost>::run_fresh_cli_inner(project, allowed, vec![], Some(&mut receipt)).unwrap(), 0);
    let ledger = receipt.expect("the ordinary fresh CLI entry did not arm");
    // Task.Join can return just before its same worker drops BodyReceipt.
    let stop = Instant::now() + Duration::from_secs(4);
    let events = loop {
        let (reserved, live, events) = ledger.snapshot();
        if (reserved, live) == (0, 0) {
            break events;
        }
        assert!(Instant::now() < stop, "ordinary Join owner did not retire");
        std::thread::yield_now();
    };
    let ids = events.iter().filter_map(|event| match *event {
        Event::Bound(id, Origin::Entry, None, Route::Ordinary) => Some(id),
        _ => None,
    }).collect::<Vec<_>>();
    let [peer, observer, independent] = ids.as_slice() else {
        panic!("expected exactly three ordinary Task identities: {events:?}");
    };
    let [peer, observer, independent] = [*peer, *observer, *independent];
    let index = |wanted: Event| {
        let mut occurrences = events.iter().enumerate().filter(|(_, event)| **event == wanted);
        let first = occurrences.next().unwrap_or_else(|| panic!("missing {wanted:?}: {events:?}")).0;
        assert!(occurrences.next().is_none(), "duplicate {wanted:?}: {events:?}");
        first
    };
    let parked = index(Event::JoinParked(observer));
    let unrelated = index(Event::Running(independent));
    let ready = index(Event::JoinReady(observer));
    let suffix = index(Event::JoinSuffix(observer));
    assert!(index(Event::Running(peer)) < parked);
    assert!(index(Event::Running(observer)) < parked);
    assert!(parked < unrelated && unrelated < ready && ready < suffix);
    assert!(unrelated < index(Event::Terminal(peer, TaskOutcome::Completed)));
    assert!(suffix < index(Event::Terminal(observer, TaskOutcome::Completed)));
    for id in ids {
        let bound = index(Event::Bound(id, Origin::Entry, None, Route::Ordinary));
        let running = index(Event::Running(id));
        let terminal = index(Event::Terminal(id, TaskOutcome::Completed));
        let body = index(Event::BodyRetired(id));
        assert!(bound < running && running < body.min(terminal));
        assert!(body.max(terminal) < index(Event::Retired(id)));
    }
}

#[test]
fn fresh_cli_source_ordinary_join_parks_while_unrelated_worker_runs() {
    let live = source(JOIN_WITNESS);
    let scope = policy(&live);
    assert_join_witness(live, Some(&scope));
}

#[test]
fn fresh_cli_archive_only_abi2_ordinary_join_parks_while_unrelated_worker_runs() {
    assert_eq!(ABI_VERSION, 2);
    let bytes = {
        let live = source(JOIN_WITNESS);
        let mut build = Build::from_checked(live.clone(), PathBuf::from("."), "join-entry", "1.0.0");
        build.allowed_modules = Some(policy(&live));
        encode_for(&build, "server").unwrap()
    }; // source generation and Build are gone before open_bytes
    let restored = open_bytes(&bytes).unwrap().program;
    assert_join_witness(restored, None);
}
