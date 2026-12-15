use super::{OwnedWorkerShutdown, Vm};
use crate::builtins::TaskOutcome;
use crate::host::StdHost;
use crate::scheduler::ordinary_ownership::{Event, Ledger, Origin};
use crate::scheduler::{OwnedScheduler, SchedulerBinding};
use crate::{Span, Value};

const ROUTES: &str = r#"
fn signal() -> Channel<int64> {
    let out: Channel<int64> = Channel.Create(8);
    return out;
}
fn leaf(out: Channel<int64>, value: int64) {
    Assert(out.TrySend(value));
}
fn detached(out: Channel<int64>) {
    Task.Launch(leaf, out, 5);
}
fn parent(out: Channel<int64>) {
    Task.LaunchScoped(leaf, out, 1);
    Task.Launch(leaf, out, 2);
    Task.LaunchWith(Cancel.Token(), leaf, out, 3);
    wang func detached(out);
}
fn begin_foreign(out: Channel<int64>) {
    Task.Launch(leaf, out, 4);
}
fn begin_owned(out: Channel<int64>) {
    Task.Launch(parent, out);
}
fn verify(out: Channel<int64>) {
    AssertEq(out.Len(), 5);
    AssertEq(out.Receive(), 4);
    AssertEq(out.Receive(), 1);
    AssertEq(out.Receive(), 2);
    AssertEq(out.Receive(), 3);
    AssertEq(out.Receive(), 5);
    out.Close();
}
"#;

const FAILING_ENTRY: &str = r#"
fn finite() {}
fn main() {
    Task.Launch(finite);
    Assert(false);
}
"#;

fn loaded(source: &str) -> Vm<StdHost> {
    let project = crate::driver::build_sources(
        "main.wang",
        &[("main.wang".into(), source.into())],
    ).unwrap();
    let mut vm = Vm::new(StdHost::with_args(Vec::new()));
    vm.load(project, false).unwrap();
    vm
}

fn call(vm: &mut Vm<StdHost>, name: &str, values: Vec<Value>) -> Value {
    vm.call_function(0, name, values, Span::default()).unwrap()
}

fn install_single_worker(vm: &mut Vm<StdHost>) {
    assert!(vm.scheduler.is_none());
    let owner = OwnedScheduler::new(1, vm.fs_grants.clone());
    vm.scheduler = Some(SchedulerBinding::Owned(owner));
}

fn finish(vm: Vm<StdHost>) {
    assert_eq!(vm.finish_owned_workers(), Some(OwnedWorkerShutdown { joined: 1, panicked: 0 }));
}

fn index(events: &[Event], item: Event) -> usize {
    let mut found = events.iter().enumerate().filter(|(_, event)| **event == item);
    let first = found.next().unwrap_or_else(|| panic!("missing {item:?}: {events:?}")).0;
    assert!(found.next().is_none(), "duplicated {item:?}: {events:?}");
    first
}

fn assert_completed(events: &[Event], id: i64, origin: Origin, parent: Option<i64>) {
    let bound = index(events, Event::Bound(id, origin, parent));
    let queued = index(events, Event::Queued(id));
    let running = index(events, Event::Running(id));
    let body = index(events, Event::BodyRetired(id));
    let terminal = index(events, Event::Terminal(id, TaskOutcome::Completed));
    assert!(bound < queued && queued < running && running < body && running < terminal);
    assert!(body.max(terminal) < index(events, Event::Retired(id)));
}

#[test]
fn actual_ordinary_routes_keep_invocation_ownership_distinct_from_linkage() {
    let mut vm = loaded(ROUTES);
    install_single_worker(&mut vm);
    let signal = call(&mut vm, "signal", Vec::new());

    let mut attached = loaded(ROUTES);
    attached.attach_scheduler(vm.scheduler.as_ref().unwrap().queue().clone());
    call(&mut attached, "begin_foreign", vec![signal.clone()]);
    assert_eq!(attached.finish_owned_workers(), None);

    let (ledger, entry) = Ledger::test_entry();
    vm.ordinary_owner = Some(entry);
    call(&mut vm, "begin_owned", vec![signal.clone()]);
    // Unlike a pending-count sample, joining the finite scheduler workers
    // guarantees the body receipts have also been dropped.
    finish(vm);
    let mut control = loaded(ROUTES);
    call(&mut control, "verify", vec![signal]);

    let (reserved, live, events) = ledger.snapshot();
    assert_eq!((reserved, live), (0, 0));
    let bound = events.iter().filter_map(|event| match *event {
        Event::Bound(id, origin, parent) => Some((id, origin, parent)),
        _ => None,
    }).collect::<Vec<_>>();
    let [(root, Origin::Entry, None), (linked, a, Some(parent)), (ordinary, b, None), (with_token, c, None)] =
        bound.as_slice()
    else { panic!("expected only the actual entry and its three owned children: {bound:?}") };
    assert_eq!(*parent, *root);
    assert_eq!((*a, *b, *c), (Origin::Worker(*root), Origin::Worker(*root), Origin::Worker(*root)));
    for &(id, origin, parent) in &bound {
        assert_completed(&events, id, origin, parent);
    }
    assert_eq!(events.len(), 6 * bound.len());
    let root_terminal = index(&events, Event::Terminal(*root, TaskOutcome::Completed));
    assert!(index(&events, Event::BodyRetired(*root)) < index(&events, Event::Running(*linked)));
    assert!(index(&events, Event::Terminal(*linked, TaskOutcome::Completed)) < root_terminal);
    assert!(root_terminal < index(&events, Event::Running(*ordinary)));
    assert!(root_terminal < index(&events, Event::Running(*with_token)));
}

#[test]
fn ordinary_receipts_do_not_change_the_existing_first_error_or_cancel_a_finite_job() {
    let mut vm = loaded(FAILING_ENTRY);
    install_single_worker(&mut vm);
    let (ledger, entry) = Ledger::test_entry();
    vm.ordinary_owner = Some(entry);
    let result = vm.run();
    finish(vm);

    let diagnostics = result.unwrap_err();
    assert_eq!(diagnostics.len(), 1);
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic.message, "runtime error: assertion failed");
    let span = diagnostic.span.unwrap();
    assert!(FAILING_ENTRY[span.start as usize..span.end as usize].starts_with("Assert(false)"));

    let (reserved, live, events) = ledger.snapshot();
    assert_eq!((reserved, live), (0, 0));
    let Some(Event::Bound(id, Origin::Entry, None)) = events.first() else {
        panic!("expected one checked entry admission: {events:?}");
    };
    assert_completed(&events, *id, Origin::Entry, None);
    assert_eq!(events.len(), 6);
}

#[test]
fn unbound_reservation_rolls_back_without_a_dispatch_or_terminal_observation() {
    let (ledger, entry) = Ledger::test_entry();
    let a = entry.reserve().unwrap();
    let b = entry.reserve().unwrap();
    assert_eq!(ledger.snapshot(), (2, 0, Vec::new()));
    drop(a);
    assert_eq!(ledger.snapshot(), (1, 0, Vec::new()));
    drop(b);
    assert_eq!(ledger.snapshot(), (0, 0, Vec::new()));
}
