#[allow(dead_code)]
mod support;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "support/watch_process.rs"]
mod watch_process;
#[cfg(all(windows, target_arch = "x86_64"))]
use watch_process::Child;

use std::fs::{self, FileTimes, OpenOptions};
use std::io::Write;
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

use wang_core::driver::{build, SourceWatchSnapshot};

const MAIN: &str = r#"
import "dep.wang" as dep;
fn main() {
    let observed = dep.value();
    Io.Println("value={observed}");
    var tick = 0;
    while (tick < 600) {
        Time.SleepMs(40);
        tick += 1;
    }
}
"#;
const OLD: &str = "pub fn value() -> int { return 11; }";
const NEW: &str = "pub fn value() -> int { return 22; }";

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let path = support::exclusive_temp_dir("watch-source-bytes");
        fs::write(path.join("main.wang"), MAIN).unwrap();
        fs::write(path.join("dep.wang"), OLD).unwrap();
        Self(path)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for name in ["main.wang", "dep.wang", "new_dep.wang", "later.wang", "later.pending", "wang.toml", "wang.lock", "main.pending", "wang.pending", "first.release", "second.release"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let nested = self.0.join("nested");
        for name in ["main.wang", "wang.toml", "wang.pending"] {
            let _ = fs::remove_file(nested.join(name));
        }
        let _ = fs::remove_dir(nested.join("wang.toml"));
        let _ = fs::remove_dir(nested);
        let _ = fs::remove_dir(&self.0);
    }
}

struct Running {
    child: Child,
    stdout: Receiver<String>,
    stderr: Receiver<String>,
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

fn source_command(root: &Path, input: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wang"));
    command.current_dir(root)
        .env("WANG_HOME", root.join("wang-home"))
        .env_remove("WANG_WATCH_STATS")
        .env_remove("WANG_WATCH_BODY_REUSE")
        .args(["run", input])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(all(windows, not(target_arch = "x86_64")))]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    command
}

impl Running {
    fn new(root: &Path, watch: bool) -> Self {
        Self::with_profile(root, watch, None)
    }

    fn with_profile(root: &Path, watch: bool, profile: Option<&str>) -> Self {
        let mut command = source_command(root, "main.wang");
        if let Some(profile) = profile {
            command.args(["--profile", profile]);
        }
        if watch {
            command.arg("--watch").env("WANG_WATCH_STATS", "1");
        }
        #[cfg(all(windows, target_arch = "x86_64"))]
        let (child, stdout, stderr) = watch_process::spawn(&command);
        #[cfg(not(all(windows, target_arch = "x86_64")))]
        let (child, stdout, stderr) = {
            let mut child = command.spawn().unwrap();
            let stdout = lines(child.stdout.take().unwrap());
            let stderr = lines(child.stderr.take().unwrap());
            (child, stdout, stderr)
        };
        Self { child, stdout, stderr }
    }
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn wait_for(stream: &Receiver<String>, fragment: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut preceding = Vec::new();
    loop {
        let line = stream.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap_or_else(|error| panic!("missing {fragment:?}: {error}; previous: {preceding:?}"));
        if line.contains(fragment) {
            return line;
        }
        preceding.push(line);
    }
}

fn file_time(file: &Path) -> SystemTime {
    fs::metadata(file).unwrap().modified().unwrap()
}

fn touch(file: &Path, mtime: SystemTime) {
    OpenOptions::new().write(true).open(file).unwrap()
        .set_times(FileTimes::new().set_modified(mtime)).unwrap();
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn stopping_one_live_watch_drains_its_pipes_and_leaves_the_other_serving() {
    let first = Fixture::new();
    let second = Fixture::new();
    let mut a = Running::new(&first.0, true);
    let b = Running::new(&second.0, true);
    assert_ne!(a.child.id(), b.child.id());
    for watcher in [&a, &b] {
        assert_eq!(wait_for(&watcher.stdout, "value="), "value=11");
        wait_for(&watcher.stderr, "[wang] watching");
    }
    // These programs have a finite fallback. Do not mistake natural expiry
    // for a stop acknowledgement or sleepy dispatch for pipe EOF.
    assert!(a.child.stop().unwrap());
    assert_eq!(a.stdout.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    assert_eq!(a.stderr.try_recv(), Err(mpsc::TryRecvError::Disconnected));

    replace_input(&second.0.join("dep.wang"), NEW);
    wait_for(&b.stderr, "[wang] published new program");
    assert_eq!(wait_for(&b.stdout, "value="), "value=22");
    // b exercises the same bounded cancellation path through Drop.
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn stock_source_watch_keeps_direct_mutable_interface_list_actor_aliases() {
    const A: &str = r#"
        interface Reader { fn sample(offset: int32) -> int32; }
        class Actor implements Reader {
            bias: int32;
            fn sample(offset: int32) -> int32 { return self.bias + offset; }
        }
        class Safe implements Reader {
            fn sample(offset: int32) -> int32 { return offset; }
        }
        hot var held: Actor = new Actor { bias: 11 };
        hot var actors: List<Reader> = List.New();
        fn report(label: string) {
            let first: Reader = actors[0];
            let second: Reader = actors[1];
            let n = actors.Len();
            let one = first.sample(1);
            let two = second.sample(2);
            Io.Println("{label}: {n} {one} {two}");
        }
        fn main() {
            if (actors.Len() == 0) {
                actors.Push(held);
                actors.Push(held);
            }
            held.bias += 2;
            report("A");
            var ticks: int32 = 0;
            while (ticks < 1200) {
                if (Fs.Exists("second.release")) {
                    held.bias += 2;
                    report("A-continued");
                    return;
                }
                Time.SleepMs(10);
                ticks += 1;
            }
        }
    "#;
    let b = A.replace("self.bias + offset", "self.bias * 2 + offset")
        .replace("bias: 11", "bias: 91")
        .replace("report(\"A", "report(\"B");
    let c = b.replace("class Actor implements Reader", "class Actor")
        .replace("actors.Push(held)", "actors.Push(new Safe {})")
        .replace("fn main()", "fn trap(n: int32) -> int32 { return 1 / n; } var must_not_start: int32 = trap(0); fn main()")
        .replace("report(\"B", "report(\"C");

    let fixture = Fixture::new();
    let main = fixture.0.join("main.wang");
    fs::write(fixture.0.join("wang.toml"),
        "[package]\nname='actor-list'\nentry='main.wang'\n[modules]\nallow=['Io','List','Fs','Time']\n",
    ).unwrap();
    replace_input(&main, A);
    let mut command = source_command(&fixture.0, "main.wang");
    command.arg("--watch").env("WANG_WATCH_STATS", "1");
    let (child, stdout, stderr) = watch_process::spawn_capped(&command);
    let mut watcher = Running { child, stdout, stderr };
    let pid = watcher.child.id();
    let next = |expected: &str| {
        let line = watcher.stdout.recv_timeout(Duration::from_secs(8)).expect("missing actor list output");
        assert_eq!(line, expected);
    };
    next("A: 2 14 15");
    wait_for(&watcher.stderr, "[wang] watching");
    replace_input(&main, &b);
    wait_for(&watcher.stderr, "published new program");
    next("B: 2 31 32");

    replace_input(&main, &c);
    wait_for(&watcher.stderr, "published new program");
    let denied = wait_for(&watcher.stderr, "E_HOT_SCHEMA_INCOMPATIBLE");
    assert!(denied.contains("actors[0]") && denied.contains("paired local implementation")
        && denied.contains("old module kept serving"), "{denied:?}");

    // Only a post-refusal fixture marker can allow the old generation's
    // final trace. No buffered pre-refusal heartbeat can satisfy this.
    fs::File::create_new(fixture.0.join("second.release")).unwrap();
    next("B-continued: 2 35 36");
    assert_eq!(watcher.child.id(), pid);
    watcher.child.finish();
    assert!(watcher.stdout.try_iter().next().is_none());
    assert!(!fixture.0.join("wang.lock").exists());
}

#[test]
fn same_timestamp_dependency_edit_matches_a_cold_process() {
    let fixture = Fixture::new();
    let dep = fixture.0.join("dep.wang");
    let watcher = Running::new(&fixture.0, true);
    assert_eq!(wait_for(&watcher.stdout, "value=11"), "value=11");
    assert_eq!(wait_for(&watcher.stderr, "source-watch syntax"),
        "[wang] source-watch syntax phase=initial hits=0 misses=2 checked=true");
    wait_for(&watcher.stderr, "[wang] watching");

    let original = file_time(&dep);
    touch(&dep, original - Duration::from_secs(60));
    let preserved = file_time(&dep);
    assert_ne!(preserved, original, "the metadata-only control did not edit mtime");
    assert!(matches!(watcher.stderr.recv_timeout(Duration::from_millis(650)),
        Err(mpsc::RecvTimeoutError::Timeout)), "metadata alone triggered a rebuild");

    assert_eq!(OLD.len(), NEW.len());
    {
        // Overwrite the same byte window instead of truncating the file.
        let mut file = OpenOptions::new().write(true).open(&dep).unwrap();
        file.write_all(NEW.as_bytes()).unwrap();
        file.set_times(FileTimes::new().set_modified(preserved)).unwrap();
    }
    assert_eq!(file_time(&dep), preserved, "filesystem did not preserve mtime");
    assert_eq!(fs::metadata(&dep).unwrap().len(), OLD.len() as u64);
    let stats = wait_for(&watcher.stderr, "phase=reload");
    assert_eq!(stats, "[wang] source-watch syntax phase=reload hits=1 misses=1 checked=true");
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=reload"),
        "[wang] source-watch semantic phase=reload hits=0 checks=1 checked=true");
    wait_for(&watcher.stderr, "[wang] published new program");
    let reloaded = wait_for(&watcher.stdout, "value=22");

    let cold = Running::new(&fixture.0, false);
    assert_eq!(reloaded, wait_for(&cold.stdout, "value=22"));
    assert_eq!(reloaded, "value=22");
    println!("{stats}; warm={reloaded}; cold={reloaded}; equal mtime and length");
}

#[test]
fn watch_baseline_never_acknowledges_source_bytes_that_were_not_checked() {
    let fixture = Fixture::new();
    let main = fixture.0.join("main.wang");
    let original = build(&main).unwrap();
    let previous = SourceWatchSnapshot::for_build(&original, None);

    let dep = fixture.0.join("dep.wang");
    fs::write(&dep, NEW).unwrap();
    assert_eq!(SourceWatchSnapshot::for_build(&original, None), previous);
    assert_ne!(SourceWatchSnapshot::capture(&original.watch_paths), previous);

    // A fresh dependency was loaded in this attempt. If it changes again
    // before publication, using its post-build disk bytes loses that edit.
    let new_dep = fixture.0.join("new_dep.wang");
    fs::write(&new_dep, OLD).unwrap();
    fs::write(&main, MAIN.replace("dep.wang", "new_dep.wang")).unwrap();
    let observed = SourceWatchSnapshot::capture(&original.watch_paths);
    let candidate = build(&main).unwrap();
    let baseline = SourceWatchSnapshot::for_build(&candidate, Some(&observed));
    assert_eq!(SourceWatchSnapshot::capture(&candidate.watch_paths), baseline);
    fs::write(&new_dep, NEW).unwrap();
    fs::write(fixture.0.join("wang.toml"), "[package]\nname = \"fresh\"\n").unwrap();
    assert_eq!(SourceWatchSnapshot::for_build(&candidate, Some(&observed)), baseline);
    assert_ne!(SourceWatchSnapshot::capture(&candidate.watch_paths), baseline);
}

fn replace_input(path: &Path, text: &str) {
    let pending = path.with_extension("pending");
    fs::write(&pending, text).unwrap();
    fs::rename(&pending, path).unwrap();
}

#[test]
fn source_watch_withdrawal_requires_different_confirmed_bytes() {
    use wang_core::driver::{SourceWatchError, SourceWatchSession};

    let fixture = Fixture::new();
    let path = fixture.0.join("main.wang");
    let pending = fixture.0.join("main.pending");
    let mut session = SourceWatchSession::default();
    let original_build = session.build_path(&path, None).unwrap();
    let expected_baseline = session.snapshot_for_build(&original_build, None);
    let (baseline, queued) = session.snapshot_for_offer(&original_build, &expected_baseline);
    assert_eq!(baseline, expected_baseline);
    fs::rename(&path, &pending).unwrap();
    let unavailable = baseline.recapture();
    assert_ne!(unavailable, baseline);
    assert!(!queued.confirmed_byte_change(&unavailable, None));
    fs::rename(&pending, &path).unwrap();
    let restored = unavailable.recapture();
    assert_eq!(restored, baseline);
    assert!(!queued.confirmed_byte_change(&restored, None));

    // Simulate a successful save after the unavailable poll but before its
    // ordinary check reads the input. Only the check sees these exact bytes.
    replace_input(&path, REJECTED_REPLACEMENT);
    let result = session.build_path(&path, None);
    assert!(matches!(result, Err(SourceWatchError::Checked(_))));
    let failed = session.take_failed_watch().expect("exact attempted source reads");
    assert!(queued.confirmed_byte_change(&unavailable, Some(&failed)));
    assert!(queued.confirmed_byte_change(&baseline.recapture(), None));
}

const REJECTED_REPLACEMENT: &str = r#"
fn main() -> int64 { return "not an integer"; }
"#;

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn source_watch_rejected_new_edit_withdraws_only_pending_program() {
    const A: &str = r#"
hot var count: int64 = 10;

fn hold(marker: string, file: string) {
    Io.Println(marker);
    var ticks: int64 = 0;
    while (!Fs.Exists(file) && ticks < 1000) {
        Time.SleepMs(10);
        ticks += 1;
    }
    Assert(Fs.Exists(file));
}

fn main() {
    count += 1;
    hold("A-held", "first.release");
    Io.Println("A-resumed:{count}");
    hold("A-held-again", "second.release");
    Io.Println("A must not finish after D is queued");
}
"#;
    const B: &str = r#"
hot var count: int64 = 70;
fn main() { Io.Println("obsolete B:{count}"); }
"#;
    const D: &str = r#"
hot var count: int64 = 90;
fn main() { Io.Println("D:{count}"); }
"#;
    let fixture = Fixture::new();
    fs::write(fixture.0.join("wang.toml"), "[package]\nname = 'watch-supersede'\nentry = 'main.wang'\n").unwrap();
    let main = fixture.0.join("main.wang");
    replace_input(&main, A);
    let mut watcher = Running::new(&fixture.0, true);
    let pid = watcher.child.id();
    let next = |expected: &str| {
        let line = watcher.stdout.recv_timeout(Duration::from_secs(8)).expect("missing stdout line");
        assert_eq!(line, expected);
    };
    next("A-held");
    wait_for(&watcher.stderr, "[wang] watching");

    // Printing both held markers from one nested call per phase proves the
    // root cannot take the next offer while the test coordinates these saves.
    replace_input(&main, B);
    wait_for(&watcher.stderr, "published new program");
    replace_input(&main, REJECTED_REPLACEMENT);
    let rejected = wait_for(&watcher.stderr, "semantic phase=reload");
    assert!(rejected.ends_with("checked=false"), "{rejected}");
    fs::write(fixture.0.join("first.release"), []).unwrap();
    next("A-resumed:11");
    next("A-held-again");

    replace_input(&main, D);
    wait_for(&watcher.stderr, "published new program");
    fs::write(fixture.0.join("second.release"), []).unwrap();
    next("D:11");
    assert_eq!(watcher.child.id(), pid);
    watcher.child.finish();
    assert!(watcher.stdout.try_iter().next().is_none());
    println!("same PID {pid}: discarded obsolete queued offer, kept hot state, then installed D");
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn source_watch_reports_only_real_rejections_and_commits_as_json() {
    const A: &str = r#"
hot var count: int64 = 10;
fn main() {
    count += 1;
    Io.Println("A-running:{count}");
    var first = false;
    var second = false;
    var ticks = 0;
    while (ticks < 3500) {
        if (!first && Fs.Exists("first.release")) {
            first = true;
            Io.Println("A-after-check:{count}");
        }
        if (!second && Fs.Exists("second.release")) {
            second = true;
            Io.Println("A-after-activate:{count}");
        }
        Time.SleepMs(10);
        ticks += 1;
    }
    Assert(false);
}
"#;
    const CHECKED_NOT_RUNNABLE: &str = "pub fn read() -> int { return 5; }";
    const D: &str = r#"
hot var count: int64 = 90;
fn main() { Io.Println("D:{count}"); }
"#;
    let fixture = Fixture::new();
    fs::write(fixture.0.join("wang.toml"), "[package]\nname = 'watch-feedback'\nentry = 'main.wang'\n").unwrap();
    let main = fixture.0.join("main.wang");
    replace_input(&main, A);
    let mut command = source_command(&fixture.0, "main.wang");
    command.args(["--watch", "--error-format", "json"]);
    let (mut child, stdout, stderr) = watch_process::spawn_capped(&command);
    let format = "\"format\":\"wang-source-watch/1\"";
    let next = || {
        let row = wait_for(&stderr, format);
        assert!(row.len() <= 384, "{row}");
        let event = serde_json::from_str::<serde_json::Value>(&row).unwrap();
        assert_eq!(event["format"], "wang-source-watch/1", "{row}");
        event
    };

    assert_eq!(wait_for(&stdout, "A-running:"), "A-running:11");
    replace_input(&main, REJECTED_REPLACEMENT);
    let check = next();
    assert_eq!(check["status"], "rejected");
    assert_eq!(check["stage"], "check");
    assert!(check["diagnostics"].as_u64().unwrap() >= 1);
    assert!(check.get("generation").is_none());
    assert!(check.get("file").is_none() && check.get("message").is_none());
    fs::write(fixture.0.join("first.release"), []).unwrap();
    assert_eq!(wait_for(&stdout, "A-after-check:"), "A-after-check:11");

    // The same valid checked library is rejected at the install boundary;
    // it did not fail the compiler or take over the restartable main.
    replace_input(&main, CHECKED_NOT_RUNNABLE);
    let activate = next();
    assert_eq!(activate["status"], "rejected");
    assert_eq!(activate["stage"], "activate");
    assert_eq!(activate["code"], "E_HOT_RELOAD_ENTRY");
    assert_eq!(activate["generation"], 0);
    assert!(activate["attempt"].as_u64().unwrap() > check["attempt"].as_u64().unwrap());
    fs::write(fixture.0.join("second.release"), []).unwrap();
    assert_eq!(wait_for(&stdout, "A-after-activate:"), "A-after-activate:11");

    replace_input(&main, D);
    let applied = next();
    assert_eq!(applied["status"], "applied");
    assert_eq!(applied["generation"], 1);
    assert!(applied["attempt"].as_u64().unwrap() > activate["attempt"].as_u64().unwrap());
    assert_eq!(wait_for(&stdout, "D:"), "D:11");
    child.finish();
    assert_eq!(stdout.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    assert_eq!(stderr.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
#[test]
fn manual_source_watch_checks_the_completed_two_file_batch_once() {
    const HOLD: &str = r#"
fn hold(file: string) {
    var ticks: int64 = 0;
    while (!Fs.Exists(file) && ticks < 1000) {
        Time.SleepMs(10);
        ticks += 1;
    }
    Assert(Fs.Exists(file));
}
"#;
    const A: &str = r#"
import "dep.wang" as dep;
hot var count: int64 = 10;
fn main() {
    count += 1;
    Io.Println("A-live:{count}:{dep.value()}");
    hold("first.release");
    Io.Println("A-during-open:{count}:{dep.value()}");
    // Root-main loop: a checked commit may take over at its safe points.
    var ticks: int64 = 0;
    while (ticks < 1000) {
        Time.SleepMs(10);
        ticks += 1;
    }
    Assert(false);
}
"#;
    const D: &str = r#"
import "dep.wang" as dep;
hot var count: int64 = 90;
fn main() {
    Io.Println("D-live:{count}:{dep.value()}");
    hold("second.release");
    Io.Println("D-after-reject:{count}:{dep.value()}");
}
"#;
    const BAD: &str = r#"
import "dep.wang" as dep;
hot var count: int64 = 70;
fn main() -> int64 { return "not an int64"; }
"#;
    struct Extras<'a>(&'a Path);
    impl Drop for Extras<'_> {
        fn drop(&mut self) {
            for name in ["wang.watch-batch", "dep.pending"] {
                let _ = fs::remove_file(self.0.join(name));
            }
        }
    }
    let fixture = Fixture::new();
    let _extras = Extras(&fixture.0);
    fs::write(fixture.0.join("wang.toml"), "[package]\nname = 'manual-watch'\nentry = 'main.wang'\n").unwrap();
    let main = fixture.0.join("main.wang");
    let helper = fixture.0.join("dep.wang");
    let marker = fixture.0.join("wang.watch-batch");
    replace_input(&main, &format!("{A}{HOLD}"));
    replace_input(&helper, "pub fn value() -> int64 { return 7; }");
    fs::write(&marker, b"commit 0\n").unwrap();

    let mut command = source_command(&fixture.0, ".");
    command.args(["--watch", "--watch-batch", "--error-format", "json"]);
    let (mut child, stdout, stderr) = watch_process::spawn_capped(&command);
    let next = |phase: &str| {
        let deadline = Instant::now() + Duration::from_secs(8);
        let mut previous = Vec::new();
        loop {
            let row = stderr.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|error| panic!("{phase}: missing watch JSON: {error}; previous: {previous:?}"));
            if row.contains("\"format\":\"wang-source-watch/1\"") {
                break serde_json::from_str::<serde_json::Value>(&row)
                    .unwrap_or_else(|error| panic!("{phase}: invalid watch JSON: {error}"));
            }
            previous.push(row);
        }
    };
    struct MarkerStage { path: PathBuf, owned: bool }
    impl Drop for MarkerStage {
        fn drop(&mut self) {
            if self.owned { let _ = fs::remove_file(&self.path); }
        }
    }
    let updates = std::cell::Cell::new(0u32);
    let update_deadline = Instant::now() + Duration::from_secs(35);
    let update = |state: &str| {
        let seq = updates.get();
        updates.set(seq.checked_add(1).unwrap());
        let mut stage = MarkerStage {
            path: fixture.0.join(format!("batch-marker-{seq}.pending")), owned: false,
        };
        let mut file = OpenOptions::new().write(true).create_new(true).open(&stage.path).unwrap();
        stage.owned = true;
        file.write_all(state.as_bytes()).unwrap();
        drop(file);
        loop {
            match fs::rename(&stage.path, &marker) {
                Ok(()) => { stage.owned = false; break; }
                Err(error) if error.raw_os_error() == Some(32) && Instant::now() < update_deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("manual marker replacement {seq}: {error}"),
            }
        }
    };

    assert_eq!(wait_for(&stdout, "A-live:"), "A-live:11:7");
    update("begin 1\n");
    replace_input(&main, BAD);
    let waiting = next("waiting for begin 1");
    assert_eq!(waiting["status"], "waiting", "{waiting}");
    assert_eq!(waiting["batch"], "1");
    fs::write(fixture.0.join("first.release"), []).unwrap();
    assert_eq!(wait_for(&stdout, "A-during-open:"), "A-during-open:11:7");

    replace_input(&main, &format!("{D}{HOLD}"));
    replace_input(&helper, "pub fn value() -> int64 { return 42; }");
    update("commit 1\n");
    let (mut queued, mut applied) = (false, false);
    for _ in 0..2 {
        let row = next("queued or applied for commit 1");
        assert_eq!(row["batch"], "1", "{row}");
        assert_eq!(row["attempt"], 1, "{row}"); // no intermediate consumed an attempt
        match row["status"].as_str() {
            Some("queued") if !queued => queued = true,
            Some("applied") if !applied => {
                assert_eq!(row["generation"], 1, "{row}");
                applied = true;
            }
            _ => panic!("unexpected batch-1 report: {row}"),
        }
    }
    assert!(queued && applied);
    assert_eq!(wait_for(&stdout, "D-live:"), "D-live:11:42");

    update("begin 2\n");
    replace_input(&main, BAD);
    update("commit 2\n"); // Still valid if the watcher did not poll the short begin.
    let mut rejected = next("check rejection for commit 2");
    if rejected["status"] == "waiting" {
        assert_eq!(rejected["batch"], "2");
        rejected = next("check rejection after waiting for commit 2");
    }
    assert_eq!(rejected["status"], "rejected", "{rejected}");
    assert_eq!(rejected["stage"], "check");
    assert_eq!(rejected["batch"], "2");
    assert_eq!(rejected["attempt"], 2);
    fs::write(fixture.0.join("second.release"), []).unwrap();
    assert_eq!(wait_for(&stdout, "D-after-reject:"), "D-after-reject:11:42");
    child.finish();
    assert_eq!(stdout.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    assert_eq!(stderr.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

#[test]
fn source_watch_reuses_a_checked_candidate_only_when_the_active_inputs_match() {
    let fixture = Fixture::new();
    let manifest = fixture.0.join("wang.toml");
    let lock = fixture.0.join("wang.lock");
    let policy = |unused: &str, active: &str| format!(
        "[package]\nname = 'semantic-watch'\nentry = 'main.wang'\n\
         [modules.profiles.dev]\nallow = {active}\n\
         [modules.profiles.unused]\nallow = ['{unused}']\n"
    );
    let dev = "['Io', 'Time', 'Assert']";
    replace_input(&manifest, &policy("Assert", dev));
    replace_input(&lock, "version = 1\n");
    let program = MAIN.replace("fn main() {", "hot var visits: int = 0; fn main() { visits += 1;")
        .replace("value={observed}", "value={observed} visits={visits}");
    replace_input(&fixture.0.join("main.wang"), &program);

    let watcher = Running::with_profile(&fixture.0, true, Some("dev"));
    assert_eq!(wait_for(&watcher.stdout, "visits=1"), "value=11 visits=1");
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=initial"),
        "[wang] source-watch semantic phase=initial hits=0 checks=1 checked=true");
    wait_for(&watcher.stderr, "[wang] watching");

    replace_input(&manifest, &policy("baseenc", dev));
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=reload"),
        "[wang] source-watch semantic phase=reload hits=1 checks=0 checked=true");
    assert_eq!(wait_for(&watcher.stdout, "visits=2"), "value=11 visits=2");

    replace_input(&lock, "version = 1\n# require an exact lock identity\n");
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=reload"),
        "[wang] source-watch semantic phase=reload hits=0 checks=1 checked=true");
    assert_eq!(wait_for(&watcher.stdout, "visits=3"), "value=11 visits=3");

    replace_input(&manifest, &policy("baseenc", "['Io']"));
    wait_for(&watcher.stderr, "E_MODULE_DENIED");
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=reload"),
        "[wang] source-watch semantic phase=reload hits=0 checks=1 checked=false");
    assert!(matches!(watcher.stdout.recv_timeout(Duration::from_millis(350)),
        Err(mpsc::RecvTimeoutError::Timeout)), "denied candidate restarted the VM");

    // A failed check neither replaces the last valid program nor poisons its
    // proof; restoring the exact healthy inputs can reuse it in this process.
    replace_input(&manifest, &policy("Bytes", dev));
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=reload"),
        "[wang] source-watch semantic phase=reload hits=1 checks=0 checked=true");
    assert_eq!(wait_for(&watcher.stdout, "visits=4"), "value=11 visits=4");
}

#[test]
fn watch_installs_tightened_policy_and_never_regrants_a_capability_in_process() {
    let fixture = Fixture::new();
    let manifest = fixture.0.join("wang.toml");
    let main = fixture.0.join("main.wang");
    let policy = |deny: &str| format!(
        "[package]\nname = \"watch-policy\"\nentry = \"main.wang\"\n[modules]\n\
         allow = [\"Io\", \"Time\", \"Bytes\", \"Panic\", \"baseenc\"]\ndeny = [{deny}]\n"
    );
    let open = policy("");
    let tight = policy("\"baseenc\"");
    let program = r#"
hot var visits: int = 0;
fn main() {
    visits += 1;
    Io.Println("visits={visits}");
    var tick = 0;
    while (tick < 600) {
        Time.SleepMs(40);
        tick += 1;
    }
}
"#;
    replace_input(&manifest, &open);
    replace_input(&main, program);

    let watcher = Running::new(&fixture.0, true);
    assert_eq!(wait_for(&watcher.stdout, "visits=1"), "visits=1");
    wait_for(&watcher.stderr, "[wang] watching");

    // Only the policy changed, not a single source byte. This must install
    // the narrowed policy alongside a warm, freshly checked program.
    replace_input(&manifest, &tight);
    assert_eq!(wait_for(&watcher.stderr, "phase=reload"),
        "[wang] source-watch syntax phase=reload hits=1 misses=0 checked=true");
    assert_eq!(wait_for(&watcher.stdout, "visits=2"), "visits=2");

    replace_input(&manifest, &open);
    let denied = wait_for(&watcher.stderr, "E_HOT_RELOAD_POLICY_WIDEN");
    assert!(denied.contains("additional module(s): baseenc") && denied.contains("restart"),
        "{denied:?}");

    // This is valid as a cold build under the changed manifest, but cannot
    // regain baseenc in an already tightened watch process.
    let wants_grant = program.replace(
        "fn main() {",
        r#"import baseenc;
fn main() {
    let result = baseenc.base64url(false).decode_limited("-_8", 2);
    Io.Println("regranted bytes={result.data.Len()}");"#,
    );
    replace_input(&main, &wants_grant);
    let denied_again = wait_for(&watcher.stderr, "E_HOT_RELOAD_POLICY_WIDEN");
    assert!(denied_again.contains("old module kept serving"), "{denied_again:?}");
    assert!(matches!(watcher.stdout.recv_timeout(Duration::from_millis(300)),
        Err(mpsc::RecvTimeoutError::Timeout)), "a rejected generation executed");

    replace_input(&manifest, &tight);
    replace_input(&main, &program.replace("visits={visits}", "recovered={visits}"));
    assert_eq!(wait_for(&watcher.stdout, "recovered=3"), "recovered=3");
    println!("manifest-only warm narrowing; two widening attempts rejected; hot state recovered=3");
}

const IMPORTS_OPTIONAL_PACKAGE: &str = r#"
import baseenc;
fn main() {
    let result = baseenc.base64url(false).decode_limited("-_8", 2);
    Io.Println("decoded={result.data.Len()}");
}
"#;

fn package_manifest(grant_baseenc: bool) -> String {
    let grant = if grant_baseenc { ", \"baseenc\"" } else { "" };
    format!(
        "[package]\nname = \"manifest-probe\"\nentry = \"main.wang\"\n[modules]\n\
         allow = [\"Io\", \"Time\", \"Bytes\", \"Panic\"{grant}]\n"
    )
}

fn cold(root: &Path, input: &str) -> std::process::Output {
    #[cfg(all(windows, target_arch = "x86_64"))]
    { watch_process::output(&source_command(root, input)) }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    { source_command(root, input).output().unwrap() }
}

fn fails_before_execution(root: &Path, input: &str) -> String {
    let output = cold(root, input);
    assert!(!output.status.success() && output.stdout.is_empty(), "{input}: {output:?}");
    String::from_utf8(output.stderr).unwrap().replace('\\', "/")
}

#[test]
fn absent_manifest_is_optional_but_a_discovered_invalid_entry_is_not() {
    let fixture = Fixture::new();
    let root = &fixture.0;
    let outer = root.join("wang.toml");
    fs::write(root.join("main.wang"), IMPORTS_OPTIONAL_PACKAGE).unwrap();

    // Actual absence keeps both bare-file and directory convenience.
    for input in ["main.wang", "."] {
        let output = cold(root, input);
        assert!(output.status.success(), "{input}: {output:?}");
        assert_eq!(output.stdout, b"decoded=2\n");
    }

    let nested = root.join("nested");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("main.wang"), IMPORTS_OPTIONAL_PACKAGE).unwrap();
    fs::write(&outer, package_manifest(true)).unwrap();
    let inner = nested.join("wang.toml");
    fs::write(&inner, package_manifest(false)).unwrap();
    assert!(fails_before_execution(root, "nested/main.wang").contains("E_MODULE_DENIED"));

    // Neither bad TOML nor a TOML document with invalid manifest types can
    // select the otherwise permissive parent or a synthetic package.
    for bad in ["[modules", "[package]\nname = 7\n"] {
        replace_input(&inner, bad);
        for input in ["nested/main.wang", "nested"] {
            let err = fails_before_execution(root, input);
            assert!(err.contains("invalid nested/wang.toml"), "{input}: {err}");
        }
    }

    fs::write(&inner, [0xff]).unwrap();
    for input in ["nested/main.wang", "nested"] {
        let err = fails_before_execution(root, input);
        assert!(err.contains("cannot read nested/wang.toml"), "{input}: {err}");
    }

    fs::remove_file(&inner).unwrap();
    fs::create_dir(&inner).unwrap();
    for input in ["nested/main.wang", "nested"] {
        let err = fails_before_execution(root, input);
        assert!(err.contains("manifest is not a regular file"), "{input}: {err}");
    }
    fs::remove_dir(&inner).unwrap();
    let inherited = cold(root, "nested/main.wang");
    assert!(inherited.status.success(), "{inherited:?}");
    assert_eq!(inherited.stdout, b"decoded=2\n");
}

#[cfg(windows)]
#[test]
fn an_unreadable_manifest_is_not_an_open_project() {
    use std::os::windows::fs::OpenOptionsExt;

    let fixture = Fixture::new();
    let root = &fixture.0;
    fs::write(root.join("main.wang"), IMPORTS_OPTIONAL_PACKAGE).unwrap();
    let manifest = root.join("wang.toml");
    fs::write(&manifest, package_manifest(false)).unwrap();

    // Share denial is a real Windows read failure, without changing any ACL.
    let lock = OpenOptions::new().read(true).share_mode(0).open(&manifest).unwrap();
    for input in ["main.wang", "."] {
        let err = fails_before_execution(root, input);
        assert!(err.contains("wang.toml") && (err.contains("cannot read") || err.contains("cannot inspect")),
            "{input}: {err}");
        assert!(err.contains("(os error 32)"), "{input}: {err}");
    }
    drop(lock);
    assert!(fails_before_execution(root, "main.wang").contains("E_MODULE_DENIED"));
}

#[test]
fn live_watch_refuses_a_bad_manifest_and_recovers_under_the_last_valid_policy() {
    let fixture = Fixture::new();
    let root = &fixture.0;
    let manifest = root.join("wang.toml");
    let main = root.join("main.wang");
    let unrestricted = "[package]\nname = \"watch-manifest\"\nentry = \"main.wang\"\n";
    let restricted = package_manifest(false);
    let program = r#"
hot var visits: int = 0;
fn main() {
    visits += 1;
    Io.Println("serving={visits}");
    var tick = 0;
    while (tick < 600) {
        Time.SleepMs(40);
        tick += 1;
    }
}
"#;
    replace_input(&manifest, unrestricted);
    replace_input(&main, program);
    let watcher = Running::new(root, true);
    assert_eq!(wait_for(&watcher.stdout, "serving=1"), "serving=1");
    wait_for(&watcher.stderr, "[wang] watching");

    // An already-open VM would accept an unrestricted synthetic candidate
    // if manifest discovery ever lost the parse failure.
    replace_input(&manifest, "[modules");
    assert_rejected_manifest(&watcher, "invalid");
    assert!(matches!(watcher.stdout.recv_timeout(Duration::from_millis(300)),
        Err(mpsc::RecvTimeoutError::Timeout)), "invalid manifest restarted open watcher");

    replace_input(&manifest, &restricted);
    assert_eq!(wait_for(&watcher.stdout, "serving=2"), "serving=2");

    // A malformed manifest under the installed restricted policy must not
    // offer any program at all, rather than relying on post-check denial.
    replace_input(&manifest, "[package]\nname = 7\n");
    assert_rejected_manifest(&watcher, "invalid");
    assert!(matches!(watcher.stdout.recv_timeout(Duration::from_millis(300)),
        Err(mpsc::RecvTimeoutError::Timeout)), "invalid manifest restarted restricted watcher");

    replace_input(&manifest, unrestricted);
    wait_for(&watcher.stderr, "E_HOT_RELOAD_POLICY_WIDEN");
    assert!(matches!(watcher.stdout.recv_timeout(Duration::from_millis(300)),
        Err(mpsc::RecvTimeoutError::Timeout)), "restored open manifest widened the live policy");

    replace_input(&manifest, &restricted);
    assert_eq!(wait_for(&watcher.stdout, "serving=3"), "serving=3");
    println!("open and restricted live checks refused invalid manifests; prior policy held; repaired source watch serving=3");
}

fn assert_rejected_manifest(watcher: &Running, message: &str) {
    let error = wait_for(&watcher.stderr, message);
    assert!(error.contains("wang.toml"), "{error:?}");
    let stats = wait_for(&watcher.stderr, "phase=reload");
    assert_eq!(stats, "[wang] source-watch syntax phase=reload hits=0 misses=0 checked=false");
}


#[test]
fn missing_local_leaf_recovers_without_retouching_its_importer() {
    let fixture = Fixture::new();
    let main = fixture.0.join("main.wang");
    let later = fixture.0.join("later.wang");
    let watcher = Running::new(&fixture.0, true);
    assert_eq!(wait_for(&watcher.stdout, "value=11"), "value=11");
    wait_for(&watcher.stderr, "[wang] watching");

    let changed = MAIN.replace("dep.wang", "later.wang");
    replace_input(&main, &changed);
    wait_for(&watcher.stderr, "cannot open");
    assert_eq!(wait_for(&watcher.stderr, "syntax phase=reload"),
        "[wang] source-watch syntax phase=reload hits=0 misses=1 checked=false");
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=reload"),
        "[wang] source-watch semantic phase=reload hits=0 checks=0 checked=false");

    // The first save exists but does not parse. Another save of only that
    // dependency must retry because its actual input was observed on failure.
    replace_input(&later, "pub fn value() -> int { let = ; }");
    assert_eq!(wait_for(&watcher.stderr, "syntax phase=reload"),
        "[wang] source-watch syntax phase=reload hits=1 misses=1 checked=false");
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=reload"),
        "[wang] source-watch semantic phase=reload hits=0 checks=0 checked=false");

    replace_input(&later, NEW);
    assert_eq!(fs::read_to_string(&main).unwrap(), changed);
    assert_eq!(wait_for(&watcher.stderr, "syntax phase=reload"),
        "[wang] source-watch syntax phase=reload hits=1 misses=1 checked=true");
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=reload"),
        "[wang] source-watch semantic phase=reload hits=0 checks=1 checked=true");
    let actual = wait_for(&watcher.stdout, "value=22");
    let cold = Running::new(&fixture.0, false);
    assert_eq!(actual, wait_for(&cold.stdout, "value=22"));
    assert_eq!(actual, "value=22");
    wait_for(&watcher.stderr, "[wang] published new program");

    fs::remove_file(&later).unwrap();
    wait_for(&watcher.stderr, "cannot open");
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=reload"),
        "[wang] source-watch semantic phase=reload hits=0 checks=0 checked=false");
    replace_input(&later, "pub fn value() -> int { return 33; }");
    assert_eq!(wait_for(&watcher.stdout, "value=33"), "value=33");
    wait_for(&watcher.stderr, "[wang] published new program");

    replace_input(&main, MAIN);
    assert_eq!(wait_for(&watcher.stdout, "value=11"), "value=11");
    wait_for(&watcher.stderr, "[wang] published new program");
    replace_input(&later, "pub fn value() -> int { return 44; }");
    assert!(matches!(
        watcher.stderr.recv_timeout(Duration::from_millis(650)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ), "a removed dependency edge still triggered a reload");
    println!("same PID {}: missing then invalid local leaf recovered as {actual}; tracked deletion restored and removed edge stayed quiet", watcher.child.id());
}

#[test]
fn failed_attempt_does_not_acknowledge_a_leaf_saved_before_its_snapshot() {
    use wang_core::driver::SourceWatchSession;
    use wang_core::manifest::Project;

    let fixture = Fixture::new();
    let main = fixture.0.join("main.wang");
    let project = Project::discover(&main).unwrap();
    let mut session = SourceWatchSession::default();
    let initial = session.build_project(&project, None).unwrap();
    let baseline = SourceWatchSnapshot::for_build(&initial, None);

    replace_input(&main, &MAIN.replace("dep.wang", "later.wang"));
    let before = baseline.recapture();
    assert!(session.build_project(&project, None).is_err());
    let attempt = session.take_failed_watch().unwrap();
    replace_input(&fixture.0.join("later.wang"), NEW);

    let failed = before.after_failed_attempt(&initial.watch_paths, Some(attempt));
    assert_ne!(failed.recapture(), failed, "a post-failure save was silently acknowledged");
}

#[test]
fn invalid_utf8_watch_leaf_recovers_on_dependency_only_repair() {
    let fixture = Fixture::new();
    let main = fixture.0.join("main.wang");
    let later = fixture.0.join("later.wang");
    let watcher = Running::new(&fixture.0, true);
    assert_eq!(wait_for(&watcher.stdout, "value=11"), "value=11");
    wait_for(&watcher.stderr, "[wang] watching");

    let changed = MAIN.replace("dep.wang", "later.wang");
    replace_input(&main, &changed);
    wait_for(&watcher.stderr, "cannot open");
    wait_for(&watcher.stderr, "semantic phase=reload");
    let mut invalid = NEW.as_bytes().to_vec();
    invalid[0] = 0xff;
    fs::write(&later, &invalid).unwrap();
    wait_for(&watcher.stderr, "cannot read");
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=reload"),
        "[wang] source-watch semantic phase=reload hits=0 checks=0 checked=false");
    assert!(matches!(watcher.stderr.recv_timeout(Duration::from_millis(450)),
        Err(mpsc::RecvTimeoutError::Timeout)), "invalid input caused a retry loop");
    assert!(matches!(watcher.stdout.try_recv(), Err(mpsc::TryRecvError::Empty)));

    let original_mtime = file_time(&later);
    {
        let mut repair = OpenOptions::new().write(true).open(&later).unwrap();
        repair.write_all(NEW.as_bytes()).unwrap();
        repair.set_times(FileTimes::new().set_modified(original_mtime)).unwrap();
    }
    assert_eq!(file_time(&later), original_mtime);
    assert_eq!(fs::read_to_string(&main).unwrap(), changed);
    assert_eq!(wait_for(&watcher.stderr, "syntax phase=reload"),
        "[wang] source-watch syntax phase=reload hits=1 misses=1 checked=true");
    assert_eq!(wait_for(&watcher.stderr, "semantic phase=reload"),
        "[wang] source-watch semantic phase=reload hits=0 checks=1 checked=true");
    let reloaded = wait_for(&watcher.stdout, "value=22");
    let cold = Running::new(&fixture.0, false);
    assert_eq!(reloaded, wait_for(&cold.stdout, "value=22"));
    println!("PID {}: missing -> invalid UTF-8 -> repaired with same length/mtime; warm=cold={reloaded}",
        watcher.child.id());
}

#[test]
fn invalid_utf8_watch_baseline_uses_the_failed_read_not_a_later_save() {
    use wang_core::driver::SourceWatchSession;
    use wang_core::manifest::Project;

    let fixture = Fixture::new();
    let main = fixture.0.join("main.wang");
    let new_dep = fixture.0.join("new_dep.wang");
    let project = Project::discover(&main).unwrap();
    let mut session = SourceWatchSession::default();
    let initial = session.build_project(&project, None).unwrap();
    let baseline = SourceWatchSnapshot::for_build(&initial, None);
    replace_input(&main, &MAIN.replace("dep.wang", "new_dep.wang"));
    fs::write(&new_dep, [0xf0, 0x9f]).unwrap(); // half a UTF-8 scalar
    let before = baseline.recapture();
    let diagnostics = session.build_project(&project, None).err().unwrap();
    let cold = build(&main).err().unwrap();
    assert!(diagnostics[0].message.contains("cannot read"), "{diagnostics:?}");
    assert_eq!(diagnostics[0].message, cold[0].message);
    let attempt = session.take_failed_watch().unwrap();
    replace_input(&new_dep, NEW); // repair before snapshot construction
    let failed = before.after_failed_attempt(&initial.watch_paths, Some(attempt));
    assert_ne!(failed.recapture(), failed, "a post-failure repair was silently acknowledged");
}

#[test]
fn invalid_utf8_watch_does_not_expand_into_dependency_package() {
    use wang_core::driver::SourceWatchSession;
    use wang_core::manifest::{Dependency, Project};

    let fixture = Fixture::new();
    let external = Fixture::new();
    let main = fixture.0.join("main.wang");
    let mut project = Project::discover(&main).unwrap();
    project.manifest.dependencies.insert("external".into(), Dependency {
        path: Some(external.0.to_str().unwrap().into()),
        ..Dependency::default()
    });
    let mut session = SourceWatchSession::default();
    let initial = session.build_project(&project, None).unwrap();
    let baseline = SourceWatchSnapshot::for_build(&initial, None);
    fs::write(external.0.join("wang.toml"), "[package]\nname='external'\nentry='main.wang'\n").unwrap();
    fs::write(external.0.join("dep.wang"), [0xff]).unwrap();
    replace_input(&main, "import external; fn main() {}");
    let before = baseline.recapture();
    let diagnostics = session.build_project(&project, None).err().unwrap();
    assert!(diagnostics.iter().any(|d| d.message.contains("cannot read")), "{diagnostics:?}");
    let failed = before.after_failed_attempt(&initial.watch_paths, session.take_failed_watch());
    fs::write(external.0.join("dep.wang"), NEW).unwrap();
    assert_eq!(failed.recapture(), failed, "failed package imports are not local recovery edges");
}
