#[allow(dead_code)]
mod support;

use std::fs::{self, FileTimes, OpenOptions};
use std::io::{BufRead, BufReader, Read};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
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
        let result = self.command().args(["build-lib", "input.wang", "-o"])
            .arg(self.archive(stem)).output().unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_wang"));
        command.current_dir(&self.0).env("WANG_HOME", self.0.join("wang-home")).stdin(Stdio::null());
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        command
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for name in ["input.wang", "live.wanglib", "parked.wanglib", "v1.wanglib", "v2.wanglib", "v3.wanglib", "incompatible.wanglib"] {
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
        let mut child = fixture.command().args(["run", "live.wanglib", "--watch"])
            .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let stdout = lines(child.stdout.take().unwrap());
        let stderr = logs(child.stderr.take().unwrap());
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

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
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

fn logs(reader: impl Read + Send + 'static) -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut message = Vec::new();
        for byte in BufReader::new(reader).bytes().map_while(Result::ok) {
            message.push(byte);
            // The VM's archive rejection intentionally does not include a
            // newline. Observe it before allowing the recovery publication.
            if byte == b'\n' || message.ends_with(b"; old module kept serving") {
                if tx.send(String::from_utf8_lossy(&message).trim_end().to_owned()).is_err() {
                    break;
                }
                message.clear();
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
