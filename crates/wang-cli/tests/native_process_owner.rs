#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

// These are real CLI -> generated PE -> finite child tests. Run the group
// under an independent outer Job, not just the creator being exercised.
#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_job::{Capture, Image};

const CLI: &str = env!("CARGO_BIN_EXE_wang");
const CHILD: &str = "--exact t01_finite_child --ignored --nocapture";

struct Fixture {
    dir: PathBuf,
    nonce: String,
    block: Vec<u16>,
}

impl Fixture {
    fn new() -> Self {
        let dir = support::exclusive_temp_dir("native-owner");
        let nonce = format!(
            "{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        fs::write(dir.join("nonce"), &nonce).unwrap();
        // Private child environment only. Do not modify the process used for
        // concurrent Rust tests or resolve any executable from the shell.
        let mut vars: BTreeMap<&str, OsString> = BTreeMap::new();
        for key in [
            "SYSTEMROOT",
            "WINDIR",
            "PATH",
            "USERPROFILE",
            "LOCALAPPDATA",
        ] {
            if let Some(v) = env::var_os(key) {
                vars.insert(key, v);
            }
        }
        vars.insert("TEMP", dir.clone().into_os_string());
        vars.insert("TMP", dir.clone().into_os_string());
        vars.insert("WANG_T01_NONCE", nonce.clone().into());
        vars.insert("WANG_T01_CLI", CLI.into());
        vars.insert(
            "WANG_T01_CHILD",
            env::current_exe().unwrap().into_os_string(),
        );
        let mut block = Vec::new();
        for (key, value) in vars {
            block.extend(key.encode_utf16());
            block.push(b'=' as u16);
            block.extend(value.encode_wide());
            block.push(0);
        }
        block.push(0);
        Self { dir, nonce, block }
    }

    fn capture(&self, exe: &Path, tail: &str) -> Capture {
        let mut invocation = Image::new(exe);
        invocation.tail = tail;
        invocation.cwd = Some(&self.dir);
        invocation.environment = Some(&self.block);
        invocation.capture(Some(Duration::from_secs(15))).unwrap()
    }

    fn cli(&self, args: &str, expected: i32) -> Capture {
        let output = self.capture(Path::new(CLI), args);
        let err = String::from_utf8_lossy(&output.stderr);
        // The CLI has to finish on its own. Even a signaled CLI with a live
        // grandchild in this outer Job is an infrastructure failure.
        assert!(output.issues.is_empty(), "{:?}: {err}", output.issues);
        assert_eq!(output.status.unwrap().code(), Some(expected), "{err}");
        output
    }

    fn assert_stopped(&self) {
        assert_eq!(
            fs::read_to_string(self.dir.join("ready")).unwrap(),
            self.nonce
        );
        assert!(!self.dir.join("natural-exit").exists());
        // An exclusive lease held by the child must already have closed.
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(self.dir.join("lease"))
            .expect("child still holds its lease");
        let pid: u32 = fs::read_to_string(self.dir.join("child.pid"))
            .unwrap()
            .parse()
            .unwrap();
        eprintln!(
            "owned child {pid}: nonce matched, exclusive lease closed before finite fallback"
        );
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if !thread::panicking()
            && self.dir.parent() == Some(env::temp_dir().as_path())
            && fs::read_to_string(self.dir.join("nonce")).as_deref().ok()
                == Some(self.nonce.as_str())
        {
            fs::remove_dir_all(&self.dir).unwrap();
        }
    }
}

fn require_fixture() -> String {
    let nonce = env::var("WANG_T01_NONCE").unwrap();
    assert_eq!(fs::read_to_string("nonce").unwrap(), nonce);
    assert_eq!(
        env::current_exe().unwrap(),
        PathBuf::from(env::var_os("WANG_T01_CHILD").unwrap())
    );
    nonce
}

fn await_file(path: &Path, nonce: &str, seconds: u64) {
    let start = Instant::now();
    while fs::read_to_string(path).as_deref().ok() != Some(nonce) {
        assert!(
            start.elapsed() < Duration::from_secs(seconds),
            "missing {path:?}"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
#[ignore = "finite child entered only by the nonce-checked fixtures"]
fn t01_finite_child() {
    let nonce = require_fixture();
    let _lease = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open("lease")
        .unwrap();
    fs::write("child.pid", std::process::id().to_string()).unwrap();
    fs::write("ready", &nonce).unwrap();
    thread::sleep(Duration::from_secs(6));
    fs::write("natural-exit", nonce).unwrap();
}

#[test]
#[ignore = "same-image sibling owned by a different Job"]
fn t01_sibling() {
    let nonce = require_fixture();
    fs::write("sibling", &nonce).unwrap();
    await_file(Path::new("release"), &nonce, 12);
    fs::write("survived", nonce).unwrap();
}

#[test]
#[ignore = "finite inherited-writer control for the process supervisor"]
fn t01_parent_exits_first() {
    let nonce = require_fixture();
    // This parent is already in the test Job. Its child inherits membership
    // at creation and deliberately holds the captured handles past root exit.
    let mut child = Command::new(env::current_exe().unwrap())
        .args(CHILD.split_ascii_whitespace())
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    await_file(Path::new("ready"), &nonce, 3);
    assert!(child.try_wait().unwrap().is_none());
}

#[test]
fn root_exit_does_not_wait_for_a_descendant_holding_both_pipes() {
    let f = Fixture::new();
    let output = f.capture(
        &env::current_exe().unwrap(),
        "--exact t01_parent_exits_first --ignored",
    );
    assert_eq!(output.status.unwrap().code(), Some(0));
    assert_eq!(output.issues, ["native image exited with live descendants"]);
    f.assert_stopped();
}

#[test]
fn supervised_cli_preserves_both_streams_and_a_real_child_with_the_default_watchdog() {
    let f = Fixture::new();
    let line = "x".repeat(2048);
    let src = r#"
import os;
@Test fn child_ok() {
    let r = os.exec(os.env("WANG_T01_CLI"), ["version"], "");
    AssertEq(Json.AsI64(Json.Get(r, "code")), 0);
    AssertEq(Json.AsString(Json.Get(r, "stdout")), "wang VERSION\n");
    var i = 0;
    while (i < 64) {
        os.stdio_write("stderr", "ERR-BLOCK");
        Io.Print("OUT-BLOCK");
        i += 1;
    }
}
"#
    .replace("VERSION", env!("CARGO_PKG_VERSION"))
    .replace("BLOCK", &line);
    fs::write(f.dir.join("child.test.wang"), src).unwrap();
    let output = f.cli("test . child_ok --group child --native --strict -v -j 1", 0);
    assert_eq!(output.stderr, format!("ERR-{line}").repeat(64).as_bytes());
    let text = String::from_utf8(output.stdout).unwrap();
    let expected = format!("OUT-{line}").repeat(64);
    assert!(text.ends_with(&format!(
        "{expected}\ntest child_ok ... ok\nnative: 1 passed, 0 failed, 0 unsupported, 1 file(s)\n"
    )));
}

#[test]
fn native_timeout_only_reaps_its_own_tree_preserving_first_failure() {
    let f = Fixture::new();
    fs::write(f.dir.join("a.test.wang"), r#"
import os;
@Test fn a_first() { Panic("primary diagnostic"); }
@Test fn b_child() {
    let r = os.exec(os.env("WANG_T01_CHILD"), ["--exact", "t01_finite_child", "--ignored", "--nocapture"], "");
    AssertEq(Json.AsI64(Json.Get(r, "code")), 0);
}
@Test fn c_tail() { Io.Println("forbidden-tail"); }
"#).unwrap();
    fs::write(
        f.dir.join("b.test.wang"),
        r#"
@Test fn independent() { Io.Println("healthy-file"); }
"#,
    )
    .unwrap();
    let output = thread::scope(|scope| {
        let sibling = scope.spawn(|| {
            f.capture(
                &env::current_exe().unwrap(),
                "--exact t01_sibling --ignored",
            )
        });
        await_file(&f.dir.join("sibling"), &f.nonce, 3);
        let output = f.cli(
            "test . --native --strict -v -j 2 --native-timeout-ms 1500",
            1,
        );
        fs::write(f.dir.join("release"), &f.nonce).unwrap();
        let other = sibling.join().unwrap();
        assert!(other.issues.is_empty(), "{:?}", other.issues);
        assert_eq!(other.status.unwrap().code(), Some(0));
        output
    });
    f.assert_stopped();
    assert_eq!(fs::read_to_string(f.dir.join("survived")).unwrap(), f.nonce);
    let out = String::from_utf8(output.stdout).unwrap();
    let err = String::from_utf8(output.stderr).unwrap();
    assert_eq!(err.lines().next(), Some("primary diagnostic"), "{err}");
    assert_eq!(err.matches("primary diagnostic").count(), 1);
    assert!(
        err.contains("native execution timed out after 1500 ms"),
        "{err}"
    );
    assert!(
        !err.contains("cleanup incomplete") && !err.contains("cannot terminate"),
        "{err}"
    );
    assert!(out.contains("test a_first ... FAILED"), "{out}");
    assert!(
        !out.contains("forbidden-tail") && !out.contains("test b_child ..."),
        "{out}"
    );
    assert!(
        out.contains("healthy-file\ntest independent ... ok"),
        "{out}"
    );
    assert!(
        out.ends_with("native: 1 passed, 0 failed, 0 unsupported, 2 file(s), 1 file error(s)\n"),
        "{out}"
    );
}

#[test]
#[ignore = "finite child entered only by the nonce-checked capture fixture"]
fn t01_tiny_cap_child() {
    use std::io::Write;

    let nonce = require_fixture();
    let _lease = fs::OpenOptions::new().write(true).create_new(true)
        .share_mode(0).open("lease").unwrap();
    fs::write("child.pid", std::process::id().to_string()).unwrap();
    fs::write("ready", &nonce).unwrap();
    {
        let mut err = std::io::stderr().lock();
        err.write_all(b"original diagnostic\n").unwrap();
        err.flush().unwrap();
    }
    {
        let mut out = std::io::stdout().lock();
        out.write_all(&[b'x'; 96]).unwrap();
        out.flush().unwrap();
    }
    thread::sleep(Duration::from_secs(3));
    fs::write("natural-exit", nonce).unwrap();
}

#[test]
fn native_capture_ceiling_preserves_prefix_and_retires_the_owned_image() {
    let fixture = Fixture::new();
    let exe = env::current_exe().unwrap();
    let mut image = Image::new(&exe);
    image.tail = "--exact t01_tiny_cap_child --ignored --nocapture";
    image.cwd = Some(&fixture.dir);
    image.environment = Some(&fixture.block);
    let output = image.capture_native_test_with_limits(Duration::from_secs(5), 64).unwrap();
    assert_eq!(output.issues, ["native stdout capture exceeded 64 bytes"]);
    assert!(output.status.is_some());
    assert_eq!(output.stdout.len(), 64);
    assert_eq!(output.stderr, b"original diagnostic\n");
    fixture.assert_stopped();
}

#[test]
fn native_timeout_rejects_non_execution_and_invalid_budgets() {
    let f = Fixture::new();
    for args in [
        "test . --native-timeout-ms 1",
        "test . --native --native-timeout-ms 0",
        "test . --native --native-timeout-ms -1",
        "test . --native --native-timeout-ms bad",
        "test . --native --list-groups --native-timeout-ms 1",
        "test . --native --list --native-timeout-ms 1",
    ] {
        let output = f.cli(args, 2);
        assert!(
            output.stdout.is_empty() && !output.stderr.is_empty(),
            "{args}"
        );
    }
}
