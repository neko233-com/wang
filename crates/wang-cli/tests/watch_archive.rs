#[allow(dead_code)]
mod support;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "support/watch_process.rs"]
mod watch_process;
#[cfg(all(windows, target_arch = "x86_64"))]
use watch_process::Child;

use std::fs::{self, FileTimes, OpenOptions};
#[cfg(not(all(windows, target_arch = "x86_64")))]
use std::io::{BufRead, BufReader, Read};
#[cfg(all(windows, not(target_arch = "x86_64")))]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
#[cfg(not(all(windows, target_arch = "x86_64")))]
use std::process::Child;
use std::sync::mpsc::{self, Receiver};
#[cfg(not(all(windows, target_arch = "x86_64")))]
use std::thread;
use std::time::{Duration, Instant, SystemTime};

const COUNTER: &str = r#"
hot var total: int = SEED;
var local: int = 0;
fn main() {
    while (true) {
        total += 1;
        local += 1;
        Io.Println("LABEL:{total}:{local}");
        FINISH
        Time.SleepMs(45);
    }
}
"#;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let root = support::exclusive_temp_dir("watch-archive-content");
        let fixture = Self(root);
        for (name, seed, finish) in [
            ("v1", "100", ""),
            ("v2", "900", ""),
            ("v3", "900", "if (local == 2) { return; }"),
        ] {
            fixture.pack(name, &COUNTER.replace("SEED", seed).replace("LABEL", name).replace("FINISH", finish));
        }
        fixture.pack("incompatible", r#"
hot var total: string = "not an integer";
fn main() { Io.Println("incompatible must not execute"); }
"#);
        fs::copy(fixture.archive("v1"), fixture.archive("live")).unwrap();
        fixture
    }

    fn archive(&self, stem: &str) -> PathBuf {
        self.0.join(format!("{stem}.wanglib"))
    }

    fn pack(&self, stem: &str, source: &str) {
        fs::write(self.0.join("input.wang"), source).unwrap();
        #[cfg(all(windows, target_arch = "x86_64"))]
        let result = watch_process::output(
            self.command().args(["build-lib", "input.wang", "-o"]).arg(format!("{stem}.wanglib")),
        );
        #[cfg(not(all(windows, target_arch = "x86_64")))]
        let result = self.command().args(["build-lib", "input.wang", "-o"])
            .arg(self.archive(stem)).output().unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_wang"));
        command.current_dir(&self.0).env("WANG_HOME", self.0.join("wang-home")).stdin(Stdio::null());
        #[cfg(all(windows, not(target_arch = "x86_64")))]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        command
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for name in ["input.wang", "live.wanglib", "parked.wanglib", "v1.wanglib", "v2.wanglib", "v3.wanglib", "incompatible.wanglib", "bad-init.wanglib"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(self.archive("live"));
        let _ = fs::remove_dir(&self.0);
    }
}

struct Running {
    child: Child,
    stdout: Receiver<String>,
    stderr: Receiver<String>,
    total: u64,
    local: u64,
    last_label: String,
}

impl Running {
    fn new(fixture: &Fixture) -> Self {
        #[cfg(all(windows, target_arch = "x86_64"))]
        let (child, stdout, stderr) = watch_process::spawn(
            fixture.command().args(["run", "live.wanglib", "--watch"]),
        );
        #[cfg(not(all(windows, target_arch = "x86_64")))]
        let (child, stdout, stderr) = {
            let mut child = fixture.command().args(["run", "live.wanglib", "--watch"])
                .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
            let stdout = lines(child.stdout.take().unwrap());
            let stderr = lines(child.stderr.take().unwrap());
            (child, stdout, stderr)
        };
        Self { child, stdout, stderr, total: 100, local: 0, last_label: String::new() }
    }

    fn read(&mut self, deadline: Instant) -> String {
        let line = self.stdout.recv_timeout(deadline.saturating_duration_since(Instant::now())).unwrap();
        let fields: Vec<_> = line.split(':').collect();
        assert_eq!(fields.len(), 3, "unexpected output: {line}");
        let label = fields[0];
        assert!(matches!(label, "v1" | "v2" | "v3"), "unexpected program ran: {line}");
        assert_eq!(fields[1].parse::<u64>().unwrap(), self.total + 1, "hot counter: {line}");
        let expected_local = if label == self.last_label { self.local + 1 } else { 1 };
        assert_eq!(fields[2].parse::<u64>().unwrap(), expected_local, "ordinary counter: {line}");
        self.total += 1;
        self.local = expected_local;
        self.last_label = label.to_owned();
        line
    }

    fn wait_label(&mut self, wanted: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            let result = self.read(deadline);
            if self.last_label == wanted {
                return result;
            }
        }
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    fn finish(&mut self) {
        self.child.finish();
    }

    #[cfg(not(all(windows, target_arch = "x86_64")))]
    fn finish(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success(), "archive watch ended with {status}");
                break;
            }
            assert!(Instant::now() < deadline, "archive watch did not exit");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
fn lines(reader: impl Read + Send + 'static) -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(reader).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    rx
}

fn wait_log(stderr: &Receiver<String>, wanted: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut seen = Vec::new();
    loop {
        let line = stderr.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap_or_else(|error| panic!("missing {wanted:?}: {error}; previous: {seen:?}"));
        if line.contains(wanted) {
            return line;
        }
        seen.push(line);
    }
}

fn touch(file: &Path, stamp: SystemTime) {
    OpenOptions::new().write(true).open(file).unwrap().set_times(FileTimes::new().set_modified(stamp)).unwrap();
}

fn stamp(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

#[test]
fn cli_archive_watch_uses_content_and_keeps_state_through_rejection() {
    let fixture = Fixture::new();
    let live = fixture.archive("live");
    let v1 = fs::read(&live).unwrap();
    let v2 = fixture.archive("v2");
    let replacement = fs::read(&v2).unwrap();
    assert_ne!(replacement, v1);
    assert_eq!(replacement.len(), v1.len());

    let mut watcher = Running::new(&fixture);
    let id = watcher.child.id();
    assert_eq!(watcher.wait_label("v1"), "v1:101:1");
    wait_log(&watcher.stderr, "[wanglib] watching");

    let original = stamp(&live);
    touch(&live, original - Duration::from_secs(120));
    let preserved = stamp(&live);
    assert_ne!(original, preserved);
    assert_eq!(fs::read(&live).unwrap(), v1);
    assert_eq!(watcher.stderr.recv_timeout(Duration::from_millis(650)), Err(mpsc::RecvTimeoutError::Timeout));

    let parked = fixture.archive("parked");
    fs::rename(&live, &parked).unwrap();
    assert_eq!(watcher.stderr.recv_timeout(Duration::from_millis(650)), Err(mpsc::RecvTimeoutError::Timeout));
    fs::create_dir(&live).unwrap();
    let read_error = wait_log(&watcher.stderr, "[wanglib] reload rejected:");
    assert!(read_error.contains("not a regular archive file"), "{read_error}");
    assert_eq!(watcher.stderr.recv_timeout(Duration::from_millis(450)), Err(mpsc::RecvTimeoutError::Timeout));
    fs::remove_dir(&live).unwrap();
    fs::rename(&parked, &live).unwrap();
    assert_eq!(watcher.stderr.recv_timeout(Duration::from_millis(450)), Err(mpsc::RecvTimeoutError::Timeout));
    assert!(watcher.wait_label("v1").starts_with("v1:102:"));

    touch(&v2, preserved);
    fs::rename(&v2, &live).unwrap();
    assert_eq!(stamp(&live), preserved);
    assert_eq!(fs::metadata(&live).unwrap().len(), v1.len() as u64);
    assert_eq!(fs::read(&live).unwrap(), replacement);
    let applied = watcher.wait_label("v2");
    assert!(applied.ends_with(":1"));
    wait_log(&watcher.stderr, "[wanglib] unload old + install new");

    fs::rename(fixture.archive("incompatible"), &live).unwrap();
    let rejected = wait_log(&watcher.stderr, "[wang] hot-swap rejected:");
    assert!(rejected.contains("old module kept serving"), "{rejected}");
    for _ in 0..8 {
        assert!(watcher.wait_label("v2").starts_with("v2:"));
    }
    assert_eq!(watcher.stderr.recv_timeout(Duration::from_millis(450)), Err(mpsc::RecvTimeoutError::Timeout));

    fs::rename(fixture.archive("v3"), &live).unwrap();
    let recovered = watcher.wait_label("v3");
    assert!(recovered.ends_with(":1"));
    assert!(watcher.wait_label("v3").ends_with(":2"));
    assert_eq!(watcher.child.id(), id);
    watcher.finish();
    println!("same PID {id}: compatible {applied}, incompatible rejected, recovered {recovered}");
}


#[test]
fn archive_install_notice_excludes_a_candidate_whose_initialization_failed() {
    let fixture = Fixture::new();
    fixture.pack("bad-init", r#"
hot var total: int = 900;
fn prepare() -> int {
    total += 100;
    Panic("candidate startup aborted");
    return 0;
}
let ready: int = prepare();
fn main() { Io.Println("bad candidate must not serve"); }
"#);
    let live = fixture.archive("live");
    let mut watcher = Running::new(&fixture);
    let pid = watcher.child.id();
    assert_eq!(watcher.wait_label("v1"), "v1:101:1");
    wait_log(&watcher.stderr, "[wanglib] watching");

    fs::rename(fixture.archive("bad-init"), &live).unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let line = watcher.stderr.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("expected VM rejection for a source-checked candidate");
        assert!(!line.starts_with("[wanglib] unload old + install new:"), "uncommitted candidate reported as installed: {line}");
        if line.contains("[wang] hot-swap rejected:") {
            assert!(line.contains("failed to initialize global") && line.contains("candidate startup aborted"), "{line}");
            assert!(line.contains("old module kept serving"), "{line}");
            break;
        }
    }
    for _ in 0..5 {
        assert!(watcher.wait_label("v1").starts_with("v1:"), "old code must keep serving its live counter");
    }

    fs::rename(fixture.archive("v3"), &live).unwrap();
    wait_log(&watcher.stderr, "[wanglib] unload old + install new:");
    assert!(watcher.wait_label("v3").ends_with(":1"));
    assert!(watcher.wait_label("v3").ends_with(":2"));
    assert_eq!(watcher.child.id(), pid);
    watcher.finish();
}

#[test]
fn archive_restore_live_image_after_rejection_keeps_the_current_cli_entry() {
    let fixture = Fixture(support::exclusive_temp_dir("watch-archive-restore-live"));
    let finite_a = COUNTER.replace("SEED", "100").replace("LABEL", "v1")
        .replace("FINISH", "if (local == 240) { return; }");
    let finite_c = COUNTER.replace("SEED", "900").replace("LABEL", "v3")
        .replace("FINISH", "if (local == 2) { return; }");
    fixture.pack("v1", &finite_a);
    fixture.pack("incompatible", r#"
hot var total: string = "different schema";
fn main() { Io.Println("incompatible must not execute"); }
"#);
    fixture.pack("v3", &finite_c);
    let live = fixture.archive("live");
    fs::copy(fixture.archive("v1"), &live).unwrap();
    let original = fs::read(&live).unwrap();
    let mut watcher = Running::new(&fixture);
    let pid = watcher.child.id();
    assert_eq!(watcher.wait_label("v1"), "v1:101:1");
    wait_log(&watcher.stderr, "[wanglib] watching");

    fs::rename(fixture.archive("incompatible"), &live).unwrap();
    let rejected = wait_log(&watcher.stderr, "[wang] hot-swap rejected:");
    assert!(rejected.contains("old module kept serving"), "{rejected}");

    fs::rename(fixture.archive("v1"), &live).unwrap();
    assert_eq!(fs::read(&live).unwrap(), original);
    // Let several real poll periods elapse while checking consecutive
    // outputs; buffering alone cannot end this observation window early.
    let steady_until = Instant::now() + Duration::from_millis(750);
    let deadline = steady_until + Duration::from_secs(3);
    let mut visits = 0;
    while Instant::now() < steady_until || visits < 8 {
        let line = watcher.read(deadline);
        assert!(line.starts_with("v1:"), "{line}");
        visits += 1;
    }
    assert_eq!(watcher.stderr.try_recv(), Err(mpsc::TryRecvError::Empty));

    fs::rename(fixture.archive("v3"), &live).unwrap();
    wait_log(&watcher.stderr, "[wanglib] unload old + install new:");
    assert!(watcher.wait_label("v3").ends_with(":1"));
    assert!(watcher.wait_label("v3").ends_with(":2"));
    assert_eq!(watcher.child.id(), pid);
    watcher.finish();
    println!("same PID {pid}: refused candidate, preserved restored live image, applied distinct image");
}

#[test]
fn archive_restore_live_image_supersedes_pending_without_hiding_a_real_install() {
    use std::sync::Arc;
    use wang_core::driver::{self, Build};
    use wang_core::wanglib::{self, ArchiveWatch};
    use wang_core::{BufferHost, Value, Vm};

    const A: &str = "var visits:int64 = 0; fn advance()->int64 { visits += 1; return visits; } fn main()->int64 { return 10 + visits; }";
    const B: &str = "var visits:int64 = 70; fn main()->int64 { return 100 + visits; }";
    let fixture = Fixture(support::exclusive_temp_dir("watch-archive-slot-restore"));
    let path = fixture.archive("live");
    let checked = |body: &str| {
        driver::build_sources("main.wang", &[("main.wang".into(), body.into())]).unwrap()
    };
    let encode = |body: &str| {
        let build = Build::from_checked(checked(body), fixture.0.clone(), "restore-slot", "1.0.0");
        wanglib::encode_for(&build, "server").unwrap()
    };
    let a = encode(A);
    let b = encode(B);
    assert_ne!(a, b);

    fs::write(&path, &a).unwrap();
    let (start, mut observer) = ArchiveWatch::open_observed(&path).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load_observed_archive(start).unwrap();
    let old = Arc::downgrade(vm.project().unwrap());
    let entry = vm.project().unwrap().entry;
    assert!(matches!(vm.run_function(entry, "advance", vec![]).unwrap(), Value::Int(1)));
    let slot = vm.reload_slot();
    fn queue(
        path: &Path, image: &[u8], observer: &mut ArchiveWatch, slot: &wang_core::interp::ReloadSlot,
        notice: &str,
    ) {
        fs::write(path, image).unwrap();
        let archive = observer.poll_observed(path).unwrap().expect("different observation");
        Vm::<BufferHost>::publish_observed_archive(slot, archive, notice.into());
    }

    queue(&path, &b, &mut observer, &slot, "superseded B");
    queue(&path, &a, &mut observer, &slot, "already live A");
    // No sleep or false absence-of-output proof: the real observer
    // returned A, and the next actual VM safe point consumed its offer.
    assert_eq!(vm.run().unwrap(), 11);
    assert_eq!(vm.reload_count, 0);
    assert!(vm.host().take_err().is_empty());
    assert!(old.ptr_eq(&Arc::downgrade(vm.project().unwrap())));

    queue(&path, &b, &mut observer, &slot, "accepted B");
    assert_eq!(vm.run().unwrap(), 170);
    assert_eq!(vm.reload_count, 1);
    assert_eq!(vm.host().take_err(), "accepted B\n");
    assert_eq!(old.strong_count(), 0);

    // The original A can legitimately install once B really is active.
    queue(&path, &a, &mut observer, &slot, "accepted A");
    assert_eq!(vm.run().unwrap(), 10);
    assert_eq!(vm.reload_count, 2);
    assert_eq!(vm.host().take_err(), "accepted A\n");

    // A side-effect-free non-archive installation invalidates A's stamp.
    vm.load(checked(B), false).unwrap();
    assert_eq!(vm.reload_count, 3);
    let (archive, _) = ArchiveWatch::open_observed(&path).unwrap();
    Vm::<BufferHost>::publish_observed_archive(&slot, archive, "accepted A after source".into());
    assert_eq!(vm.run().unwrap(), 10);
    assert_eq!(vm.reload_count, 4);
    assert_eq!(vm.host().take_err(), "accepted A after source\n");
}
