#![cfg(not(target_arch = "wasm32"))]

use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use wang_core::{driver::build_sources, BufferHost, CheckedProject, Host, Value, Vm};

const TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Default)]
struct WatchHost {
    capture: BufferHost,
    handoff: Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>,
}

impl Host for WatchHost {
    fn print(&mut self, text: &str) {
        self.capture.print(text);
    }
    fn eprint(&mut self, text: &str) {
        self.capture.eprint(text);
    }
    fn now_ms(&mut self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
    }

    fn call_extern(&mut self, name: &str, _args: &[Value]) -> Result<Value, String> {
        assert_eq!(name, "offer");
        let (start, published) = self.handoff.take().expect("one armed watcher");
        start.send(()).unwrap();
        published.recv_timeout(TIMEOUT).unwrap();
        Ok(Value::Void)
    }
}

fn arm(vm: &mut Vm<WatchHost>, project: Arc<CheckedProject>) -> thread::JoinHandle<()> {
    let slot = vm.reload_slot();
    let (start, request) = mpsc::channel();
    let (publish, published) = mpsc::channel();
    vm.host().handoff = Some((start, published));
    thread::spawn(move || {
        request.recv_timeout(TIMEOUT).unwrap();
        Vm::<WatchHost>::publish_reload(&slot, project);
        publish.send(()).unwrap();
    })
}

fn checked(src: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), src.into())]).unwrap()
}

const ATOMS: &str = r#"
fn new_atom() -> int {
    return Json.AsI64(Json.Get(Sys.SyncAtomI64New(0), "value"));
}
fn read_atom(handle: int) -> int {
    return Json.AsI64(Json.Get(Sys.SyncAtomI64Load(handle, "seq_cst"), "value"));
}
fn write_atom(handle: int, value: int) {
    Assert(Json.AsBool(Json.Get(Sys.SyncAtomI64Store(handle, value, "seq_cst"), "ok")));
}
fn see(handle: int, expected: int) {
    let deadline = Time.NowMs() + 4500;
    while (read_atom(handle) != expected) {
        Assert(Time.NowMs() < deadline);
        Time.SleepMs(1);
    }
}
"#;

fn worker_program(updated: bool) -> Arc<CheckedProject> {
    let globals = r#"
hot var gate: int = 0;
hot var ready: int = 0;
hot var result: int = 0;
hot var served: int = 7;
"#;
    let entry = if updated {
        r#"
import "pad.wang" as pad;
import "work.wang" as changed;
fn proxy(ready: int, gate: int, result: int) { changed.job(ready, gate, result); }
fn main() {
    Io.Println("new-entry");
    Io.Println(served);
    AssertEq(read_atom(ready), 1);
    AssertEq(read_atom(result), 0);
    write_atom(gate, 1);
    see(result, 101);
    Io.Println(read_atom(result));

    let later = Task.Launch(proxy, ready, gate, result);
    Assert(later.Join());
    Io.Println(read_atom(result));
}
"#
    } else {
        r#"
import "work.wang" as old;
fn proxy(ready: int, gate: int, result: int) { old.job(ready, gate, result); }
import "pad.wang" as pad;
extern fn offer();
fn serve() {
    Io.Println("old-start");
    offer();
    served += 1;
    Io.Println("old-finished");
}
fn main() {
    gate = new_atom();
    ready = new_atom();
    result = new_atom();
    let early = Task.Launch(proxy, ready, gate, result);
    see(ready, 1);
    serve();
    Panic("watcher should publish before the next root statement");
}
"#
    };
    let version = if updated { 202 } else { 101 };
    let worker = format!(
        r#"
{ATOMS}
fn checked_code() -> int {{ return {version}; }}
pub fn job(ready: int, gate: int, result: int) {{
    write_atom(ready, 1);
    see(gate, 1);
    write_atom(result, checked_code());
}}
"#
    );
    build_sources(
        "main.wang",
        &[
            ("main.wang".into(), format!("{entry}\n{globals}\n{ATOMS}")),
            ("pad.wang".into(), "pub fn pad() {}".into()),
            ("work.wang".into(), worker),
        ],
    )
    .unwrap()
}

#[test]
fn nested_call_finishes_old_and_parked_worker_never_uses_new_module_indices() {
    let mut vm = Vm::new(WatchHost::default());
    let old = worker_program(false);
    let new = worker_program(true);
    assert_ne!(
        old.modules
            .iter()
            .find(|m| m.path == "work.wang")
            .unwrap()
            .id,
        new.modules
            .iter()
            .find(|m| m.path == "work.wang")
            .unwrap()
            .id
    );
    vm.load(old, false).unwrap();
    let publisher = arm(&mut vm, new.clone());
    let exit = vm.run().unwrap();
    publisher.join().unwrap();
    assert_eq!(exit, 0);
    assert_eq!(vm.reload_count, 1);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &new));
    assert_eq!(vm.host().capture.take_err(), "");
    assert_eq!(
        vm.host().capture.take_out(),
        "old-start\nold-finished\nnew-entry\n8\n101\n202\n"
    );
}

#[test]
fn named_host_call_never_consumes_watcher_candidate_or_returns_reload_control_flow() {
    let mut vm = Vm::new(WatchHost::default());
    let old = checked(
        r#"
extern fn offer();
hot var visits: int = 31;
fn request() -> int {
    offer();
    visits += 1;
    return visits;
}
fn main() { Panic("old root must not serve once a candidate is offered"); }
"#,
    );
    let new = checked("hot var visits: int = 999; fn main() { Io.Println(visits); }");
    vm.load(old.clone(), false).unwrap();
    let publisher = arm(&mut vm, new.clone());
    let reply = vm.run_function(0, "request", Vec::new());
    publisher.join().unwrap();
    assert!(matches!(reply, Ok(Value::Int(32))), "{reply:?}");
    assert_eq!(vm.reload_count, 0);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
    assert!(vm
        .reload_slot()
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|candidate| Arc::ptr_eq(candidate.program(), &new)));
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().capture.take_out(), "32\n");
    assert_eq!(vm.reload_count, 1);
}

#[test]
fn repeated_hot_init_rejections_never_submit_workers_or_touch_shared_old_state() {
    let mut vm = Vm::new(WatchHost::default());
    let provided = r#"
hot var marker: int = 0;
hot var shared: Arc<int> = Arc.New(17);
fn setup() { marker = new_atom(); }
fn old_probe() -> int { return read_atom(marker); }
fn write_shared(mark: int, owner: Arc<int>) {
    write_atom(mark, owner.Get());
}
fn fail_closed() { Panic("checked fallible body"); }
fn start_after_commit() -> int {
    let job = Task.Launch(write_shared, marker, shared);
    Assert(job.Join());
    return read_atom(marker);
}
fn main() {}
"#;
    let base = format!("{ATOMS}\n{provided}");
    let old = checked(&base);
    vm.load(old.clone(), false).unwrap();
    vm.run_function(0, "setup", Vec::new()).unwrap();
    let Value::Arc(owner) = vm.globals()["m0::shared"].clone() else {
        panic!("expected Arc")
    };
    let references = Arc::strong_count(&owner);

    let bad: Vec<_> = [
        "let task = Task.Launch(write_shared, marker, shared); Assert(task.Join());",
        "let task = Task.LaunchScoped(write_shared, marker, shared); Assert(task.Join());",
        "let task = Task.LaunchFallible(fail_closed); Assert(!task.Join());",
        "wang func write_shared(marker, shared); see(marker, 17);",
    ]
    .into_iter()
    .map(|launch| {
        checked(&format!(
            r#"
{base}
fn candidate_start() -> int {{
    if (Thread.Id() == 1) {{
        {launch}
        Panic("failure after candidate job was admitted");
    }}
    return 0;
}}
var initial: int = candidate_start();
"#
        ))
    })
    .collect();

    for _ in 0..20 {
        for next in &bad {
            let diagnostics = vm.load(next.clone(), true).unwrap_err();
            assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
            assert_eq!(vm.reload_count, 0);
            let value = vm.run_function(0, "old_probe", Vec::new()).unwrap();
            assert!(
                matches!(value, Value::Int(0)),
                "rejected generation already wrote old shared state: {value:?}"
            );
            assert_eq!(
                diagnostics[0].code.as_deref(),
                Some("E_HOT_RELOAD_UNCOMMITTED_TASK"),
                "{diagnostics:?}"
            );
            assert_eq!(Arc::strong_count(&owner), references);
        }
    }

    let good = checked(&base);
    vm.load(good.clone(), true).unwrap();
    assert!(Arc::ptr_eq(vm.project().unwrap(), &good));
    assert_eq!(vm.reload_count, 1);
    assert!(matches!(
        vm.run_function(0, "start_after_commit", Vec::new())
            .unwrap(),
        Value::Int(17)
    ));
    assert_eq!(Arc::strong_count(&owner), references);
}

#[test]
fn cold_initializer_keeps_existing_task_admission() {
    let project = checked(&format!(
        r#"
{ATOMS}
fn worker(mark: int) {{ write_atom(mark, 42); }}
fn cold_boot() -> int {{
    if (Thread.Id() != 1) {{ return 0; }}
    let marker = new_atom();
    let task = Task.Launch(worker, marker);
    Assert(task.Join());
    return read_atom(marker);
}}
var cold_value: int = cold_boot();
fn main() {{}}
"#
    ));
    let mut vm = Vm::new(WatchHost::default());
    vm.load(project, false).unwrap();
    assert!(matches!(
        vm.globals().get("m0::cold_value"),
        Some(Value::Int(42))
    ));
    assert_eq!(vm.reload_count, 0);
}

#[test]
fn source_policy_commits_with_program_and_rolls_back_on_initialization_failure() {
    let mut vm = Vm::new(BufferHost::new());
    let broad = || Some(["Io", "Panic", "Bytes", "Assert"].into_iter().map(str::to_owned).collect());
    let tight = || Some(["Io", "Panic"].into_iter().map(str::to_owned).collect());
    let original = checked(r#"
hot var visits: int = 0;
fn main() { visits += 1; Io.Println(visits); }
"#);
    vm.load(original.clone(), false).unwrap();
    let slot = vm.reload_slot();

    let failing = checked(r#"
hot var visits: int = 999;
fn fail() -> int { Panic("candidate-policy-init"); return 0; }
let failed: int = fail();
fn main() { visits += 1; Io.Println(visits); }
"#);
    Vm::<BufferHost>::publish_source_reload(&slot, failing, tight());
    assert_eq!(vm.run().unwrap(), 0);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &original));
    assert_eq!(vm.reload_count, 0);
    assert!(vm.host().take_err().contains("candidate-policy-init"));
    assert_eq!(vm.host().take_out(), "1\n");

    // This is a valid restriction of the original open policy. If the
    // failing initializer accidentally kept its tight policy, this would
    // be treated as a forbidden widening instead.
    let bytes = checked(r#"
hot var visits: int = 999;
fn main() {
    let payload = Bytes.New(2);
    Assert(payload.Len() == 2);
    visits += 1;
    Io.Println(visits);
}
"#);
    Vm::<BufferHost>::publish_source_reload(&slot, bytes.clone(), broad());
    assert_eq!(vm.run().unwrap(), 0);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &bytes));
    assert_eq!(vm.reload_count, 1);
    assert_eq!(vm.host().take_out(), "2\n");

    let narrowed = checked(r#"
hot var visits: int = 999;
fn main() { visits += 1; Io.Println(visits); }
"#);
    Vm::<BufferHost>::publish_source_reload(&slot, narrowed.clone(), tight());
    assert_eq!(vm.run().unwrap(), 0);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &narrowed));
    assert_eq!(vm.reload_count, 2);
    assert_eq!(vm.host().take_out(), "3\n");

    // The archive/host-style publisher has no new policy. Runtime preflight
    // still observes the installed policy and denies the old Bytes reference.
    Vm::<BufferHost>::publish_reload(&slot, bytes);
    assert_eq!(vm.run().unwrap(), 0);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &narrowed));
    assert_eq!(vm.reload_count, 2);
    assert!(vm.host().take_err().contains("runtime module capability violation"));
    assert_eq!(vm.host().take_out(), "4\n");

    // Removing a restricted manifest altogether would otherwise be a
    // widening, even when the offered source does not use a new capability.
    Vm::<BufferHost>::publish_source_reload(&slot, original, None);
    assert_eq!(vm.run().unwrap(), 0);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &narrowed));
    assert_eq!(vm.reload_count, 2);
    assert!(vm.host().take_err().contains("E_HOT_RELOAD_POLICY_WIDEN"));
    assert_eq!(vm.host().take_out(), "5\n");
}
