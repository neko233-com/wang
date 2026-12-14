#[allow(dead_code)]
mod support;

use std::fs::{self, FileTimes, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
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
        for name in ["main.wang", "dep.wang", "new_dep.wang", "wang.toml", "main.pending", "wang.pending"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

struct Running {
    child: Child,
    stdout: Receiver<String>,
    stderr: Receiver<String>,
}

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

impl Running {
    fn new(root: &Path, watch: bool) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_wang"));
        command.current_dir(root)
            .env("WANG_HOME", root.join("wang-home"))
            .args(["run", "main.wang"])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if watch {
            command.arg("--watch").env("WANG_WATCH_STATS", "1");
        } else {
            command.env_remove("WANG_WATCH_STATS");
        }
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let mut child = command.spawn().unwrap();
        let stdout = lines(child.stdout.take().unwrap());
        let stderr = lines(child.stderr.take().unwrap());
        Self { child, stdout, stderr }
    }
}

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
