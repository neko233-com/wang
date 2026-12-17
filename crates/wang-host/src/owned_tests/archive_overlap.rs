use super::{await_retirement_marker, open_owned_initial, RetirementFixture};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc::{sync_channel, SyncSender},
    time::{Duration, Instant},
};
use wang_core::{
    driver::{build_sources, Build},
    host::{Host, StdHost},
    wanglib, Vm,
};

// The VM owns the real workers and reload transaction. The controller supplies
// the production ArchiveWatch's observations, not prebuilt checked projects.
// Only the VM's diagnostic, not the watcher's queue acknowledgment, permits v2.
const V1: &str = r#"
@WangSchema(id = "overlap.counter", version = 1)
class Counter {
    @WangField(id = 7) points: int64;
}
hot var counter: Counter = new Counter { points: 10 };

fn revision() -> int64 { return 117; }

fn nested_request() -> int64 {
    Fs.WriteString("@OWNED_DIR@/stop-root-nested-ready", "nested");
    let deadline = Time.NowMs() + 18000;
    while (!Fs.Exists("@OWNED_DIR@/allow-stop-nested-return")) {
        if (Time.NowMs() >= deadline) { return 92; }
        Time.SleepMs(5);
    }
    let answer = revision();
    Fs.WriteString("@OWNED_DIR@/stop-nested-return", "{answer}");
    return answer;
}

fn parked_worker() {
    Fs.WriteString("@OWNED_DIR@/v1-worker-ready", "ready");
    let deadline = Time.NowMs() + 18000;
    while (!Fs.Exists("@OWNED_DIR@/allow-v1-return")) {
        if (Time.NowMs() >= deadline) { return; }
        Time.SleepMs(5);
    }
    let answer = revision();
    Assert(answer == 117);
    Fs.WriteString("@OWNED_DIR@/v1-returning", "{answer}");
}

fn main() -> int64 {
    counter.points = counter.points + 1;
    Task.Launch(parked_worker);
    let answer = nested_request();
    let points = counter.points;
    Fs.WriteString("@OWNED_DIR@/stop-root-tail", "{answer}:{points}");
    let deadline = Time.NowMs() + 18000;
    while (Time.NowMs() < deadline) { Time.SleepMs(5); }
    return 91;
}
"#;

const BAD: &str = r#"
@WangSchema(id = "overlap.counter", version = 2)
class Counter {
    @WangField(id = 7) points: string;
}
hot var counter: Counter = new Counter { points: "not a migration" };

fn must_not_initialize() -> int64 {
    Assert(false);
    return 0;
}
var poison: int64 = must_not_initialize();
fn main() -> int64 { return 94; }
"#;

const V2: &str = r#"
@WangSchema(id = "overlap.counter", version = 2)
class Counter {
    @WangField(id = 8)
    @default(25)
    bonus: int64;
    @WangField(id = 7) credits: int64;
}
hot var counter: Counter = new Counter { bonus: 99, credits: 100 };

fn revision() -> int64 { return 211; }

fn main() -> int64 {
    let version = revision();
    let credits = counter.credits;
    let bonus = counter.bonus;
    Fs.WriteString("@OWNED_DIR@/v2-entered", "{version}:{credits}:{bonus}");
    let deadline = Time.NowMs() + 14000;
    while (!Fs.Exists("@OWNED_DIR@/allow-v2-exit")) {
        if (Time.NowMs() >= deadline) { return 93; }
        Time.SleepMs(5);
    }
    let result = credits + bonus;
    Fs.WriteString("@OWNED_DIR@/v2-exiting", "{result}");
    return result;
}
"#;

struct BoundaryHost {
    inner: StdHost,
    nested_return: PathBuf,
    rejection: SyncSender<String>,
    refusals: usize,
}

impl Host for BoundaryHost {
    fn print(&mut self, text: &str) { self.inner.print(text); }

    fn eprint(&mut self, text: &str) {
        if text.starts_with("[wang] hot-swap rejected:") {
            self.refusals += 1;
            // This is evaluated on the VM's owner thread at the moment of
            // rejection. A post-rejection marker alone would prove no order.
            assert_eq!(fs::read(&self.nested_return).unwrap().as_slice(), b"117");
            self.rejection.try_send(text.into()).expect("exactly one VM refusal");
        }
        self.inner.eprint(text);
    }

    fn now_ms(&mut self) -> i64 { self.inner.now_ms() }
    fn args(&self) -> Vec<String> { Vec::new() }
}

fn tiny_archive(root: &Path, text: &str, version: &str) -> Vec<u8> {
    let graph = build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap();
    let build = Build::from_checked(graph, root.to_path_buf(), "owned-overlap", version);
    let bytes = wanglib::encode_for(&build, "server").unwrap();
    assert!(bytes.len() <= 4096, "only tiny ordinary ABI2 fixtures");
    bytes
}

fn write_new(path: &Path, bytes: &[u8]) {
    OpenOptions::new().write(true).create_new(true).open(path).unwrap()
        .write_all(bytes).unwrap();
}

#[test]
fn watched_stateful_abi2_refusal_and_commit_preserve_in_flight_work() {
    let disk = RetirementFixture::new();
    let path = disk.dir.path();
    let staged = disk.dir.0.join("staged.wanglib");
    let v1 = tiny_archive(&disk.dir.0, &disk.source(V1), "1.0.0");
    let bad = tiny_archive(&disk.dir.0, BAD, "2.0.0-bad");
    let v2 = tiny_archive(&disk.dir.0, &disk.source(V2), "2.0.0");
    assert!(v1 != bad && v1 != v2 && bad != v2);
    write_new(&path, &v1);

    let (initial, watch) = open_owned_initial(&path, true).unwrap();
    let mut watch = watch.expect("real native-plugin observer for ordinary ABI2");
    let old = std::sync::Arc::downgrade(&initial.package().program);
    let (rejection, refusal) = sync_channel(1);
    let mut vm = Vm::new(BoundaryHost {
        inner: StdHost::with_args(Vec::new()),
        nested_return: disk.dir.0.join("stop-nested-return"),
        rejection,
        refusals: 0,
    });
    initial.install(&mut vm).unwrap();
    let slot = vm.reload_slot();

    let result = std::thread::scope(|scope| {
        let (disk, path, staged) = (&disk, &path, &staged);
        let controller = scope.spawn(move || {
            let mut offer = |image: &[u8], version: &str| {
                write_new(staged, image);
                fs::rename(staged, path).unwrap();
                let until = Instant::now() + Duration::from_secs(4);
                let ack = watch.poll_owned_native_reload_until_stopped(path, &slot,
                    || Instant::now() >= until, |package| package.display_version().to_string());
                assert_eq!(ack.unwrap().as_deref(), Some(version), "queued, not committed");
            };

            await_retirement_marker("old nested request and worker are both parked", || {
                disk.marker("stop-root-nested-ready", b"nested")
                    && disk.marker("v1-worker-ready", b"ready")
            });
            offer(&bad, "2.0.0-bad");
            assert!(disk.absent("stop-nested-return") && disk.absent("v1-returning"));
            disk.release("allow-stop-nested-return");

            let diagnostic = refusal.recv_timeout(Duration::from_secs(4)).unwrap();
            assert!(diagnostic.contains("overlap.counter")
                && diagnostic.contains("field id 7")
                && diagnostic.contains("changed type")
                && diagnostic.contains("old module kept serving"), "{diagnostic}");
            await_retirement_marker("unchanged old entry and state after actual rejection", || {
                disk.marker("stop-root-tail", b"117:11")
            });
            assert!(disk.absent("v1-returning") && disk.absent("v2-entered"));
            offer(&v2, "2.0.0");

            await_retirement_marker("live v2 on preserved id 7 and new id 8 default", || {
                disk.marker("v2-entered", b"211:11:25")
            });
            assert!(old.strong_count() > 0);
            assert!(disk.absent("v1-returning"));
            disk.release("allow-v1-return");
            await_retirement_marker("old ordinary worker used old helper after v2 commit", || {
                disk.marker("v1-returning", b"117")
            });
            await_retirement_marker("old checked graph retires before v2 is released", || {
                old.strong_count() == 0
            });
            assert!(disk.absent("v2-exiting"));
            disk.release("allow-v2-exit");
        });
        let result = vm.run();
        controller.join().unwrap();
        result
    });
    assert_eq!(result.unwrap(), 36);
    assert_eq!(vm.reload_count, 1);
    assert_eq!(vm.host().refusals, 1);
    assert!(disk.marker("v2-exiting", b"36"));
    let workers = vm.finish_owned_workers().expect("owned scheduler shutdown");
    assert!(workers.joined > 0);
    assert_eq!(workers.panicked, 0);
}
