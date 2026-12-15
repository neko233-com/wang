//! Exercise the public read-only check command in a bounded Windows Job.
#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs};
use windows_job::{Capture, Image};

const MEMBERS: [&str; 3] = ["a-type", "b-profile", "z-good"];

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let root = support::exclusive_temp_dir("workspace-check-jsonl");
        fs::create_dir(root.join("temp")).unwrap();
        Self(root)
    }

    fn member(&self, dir: &str, name: &str, source: &str, profile: bool) {
        let root = self.0.join(dir);
        fs::create_dir(&root).unwrap();
        let profile = if profile {
            "[modules.profiles.local]\nallow=['Io']\n"
        } else {
            ""
        };
        let manifest = format!(
            "[package]\nname='{name}'\nentry='main.wang'\n[build]\nbefore='not-a-real-hook.wang'\n{profile}"
        );
        fs::write(root.join("wang.toml"), manifest).unwrap();
        fs::write(root.join("main.wang"), source).unwrap();
    }

    fn run(&self, cwd: &Path, args: &str, want: i32) -> Capture {
        let mut envs = BTreeMap::<&str, OsString>::new();
        for key in ["SYSTEMROOT", "WINDIR"] {
            if let Some(value) = env::var_os(key) {
                envs.insert(key, value);
            }
        }
        for key in ["TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA", "WANG_HOME"] {
            envs.insert(key, self.0.join("temp").into());
        }
        envs.insert("PATH", "".into());
        envs.insert("GIT_ALLOW_PROTOCOL", "none".into());
        let mut block = Vec::new();
        for (key, value) in envs {
            block.extend(key.encode_utf16());
            block.push(b'=' as u16);
            block.extend(value.encode_wide());
            block.push(0);
        }
        block.push(0);

        let mut pid = None;
        let mut watch = |child, _exited, _stdout: &[u8], _stderr: &[u8]| {
            if pid.replace(child).is_some_and(|previous| previous != child) {
                return Err(std::io::Error::other("unexpected workspace check Job root change"));
            }
            Ok(false)
        };
        let mut image = Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
        image.tail = args;
        image.cwd = Some(cwd);
        image.environment = Some(&block);
        image.watch = Some(&mut watch);
        let cap = image.capture(Some(Duration::from_secs(12))).unwrap();
        let code = cap.status.and_then(|status| status.code());
        eprintln!(
            "workspace check case={args:?} pid={} rc={code:?} out={:X} err={:X}",
            pid.expect("child was not observed in its own Job"),
            Sha256::digest(&cap.stdout),
            Sha256::digest(&cap.stderr)
        );
        assert!(cap.issues.is_empty(), "{:?}", cap.issues);
        assert_eq!(code, Some(want), "{}", String::from_utf8_lossy(&cap.stderr));
        cap
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        for dir in MEMBERS {
            for file in ["wang.toml", "main.wang"] {
                let _ = fs::remove_file(self.0.join(dir).join(file));
            }
            let _ = fs::remove_dir(self.0.join(dir));
        }
        let _ = fs::remove_file(self.0.join("wang.project.toml"));
        let _ = fs::remove_dir(self.0.join("temp"));
        let _ = fs::remove_dir(&self.0);
    }
}

fn rows(out: &Capture) -> Vec<Value> {
    let text = std::str::from_utf8(&out.stderr).unwrap();
    assert!(text.ends_with('\n'), "{text:?}");
    text.lines()
        .map(|line| {
            let value: Value = serde_json::from_str(line)
                .unwrap_or_else(|err| panic!("non-JSON stderr line {line:?}: {err}"));
            let keys = value.as_object().unwrap().keys().map(String::as_str).collect::<BTreeSet<_>>();
            assert_eq!(keys, BTreeSet::from([
                "file", "line", "column", "end_line", "end_column", "severity", "code", "message", "notes",
            ]));
            value
        })
        .collect()
}

fn assert_unlocated(row: &Value) {
    for key in ["file", "line", "column", "end_line", "end_column", "code"] {
        assert_eq!(row[key], Value::Null, "{row}");
    }
    assert_eq!(row["severity"], "error");
}

#[test]
fn workspace_check_jsonl_keeps_sourced_and_setup_failures_in_member_order() {
    const BAD: &str = "// exact CRLF and scalar columns\r\nfn main() { let label = \"é🌱\"; let bad: bool = 17; }\r\n";
    const HEALTHY: &str = "fn main() { Io.Println(\"not executed\"); }\n";
    let scratch = Scratch::new();
    fs::write(
        scratch.0.join("wang.project.toml"),
        "[workspace]\nmembers=['z-good','b-profile','a-type']\n",
    ).unwrap();
    scratch.member("a-type", "typing", BAD, true);
    scratch.member("b-profile", "profile", HEALTHY, false);
    scratch.member("z-good", "trailing", HEALTHY, true);

    let out = scratch.run(&scratch.0, "check --all --profile local --error-format json", 1);
    let got = rows(&out);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0]["line"], 2);
    assert_eq!(got[0]["column"], 47);
    assert_eq!(got[0]["end_line"], 2);
    assert_eq!(got[0]["end_column"], 49);
    assert!(got[0]["file"].as_str().unwrap().replace('\\', "/").ends_with("/a-type/main.wang"));
    assert_eq!(got[0]["notes"].as_array().unwrap().last(), Some(&json!("workspace member typing (a-type)")));

    assert_unlocated(&got[1]);
    assert!(got[1]["message"].as_str().unwrap().contains("unknown module profile"));
    assert_eq!(got[1]["notes"], json!(["workspace member profile (b-profile)"]));
    assert_eq!(std::str::from_utf8(&out.stdout).unwrap().lines().collect::<Vec<_>>(), [
        "ok: 1 module(s), 1 function(s), 0 struct(s)",
        "member trailing (z-good) ... ok",
        "workspace: 3 member(s), 1 ok, 2 failed",
    ]);

    let single = scratch.run(&scratch.0.join("a-type"), "check --profile local --error-format json", 1);
    let mut expected_single = got[0].clone();
    let _ = expected_single["notes"].as_array_mut().unwrap().pop();
    assert!(single.stdout.is_empty());
    assert_eq!(rows(&single), vec![expected_single]);

    let text = scratch.run(&scratch.0, "check --all --profile local", 1);
    assert_eq!(text.stdout, out.stdout);
    let stderr = std::str::from_utf8(&text.stderr).unwrap();
    for line in ["member typing (a-type) ... failed: check failed",
        "member profile (b-profile) ... failed: unknown module profile",
        "workspace: 2 member(s) failed"] {
        assert!(stderr.contains(line), "{stderr:?}");
    }
    assert_eq!(fs::read(scratch.0.join("a-type/main.wang")).unwrap(), BAD.as_bytes());
    assert_eq!(fs::read(scratch.0.join("z-good/main.wang")).unwrap(), HEALTHY.as_bytes());
    assert!(fs::read_dir(scratch.0.join("temp")).unwrap().next().is_none());
}

#[test]
fn workspace_check_jsonl_reports_discovery_without_a_footer_or_member() {
    let scratch = Scratch::new();
    let manifest = "[workspace]\nmembers=['missing-member']\n";
    let config = scratch.0.join("wang.project.toml");
    fs::write(&config, manifest).unwrap();

    let out = scratch.run(&scratch.0, "check --all --error-format json", 1);
    assert!(out.stdout.is_empty());
    let got = rows(&out);
    assert_eq!(got.len(), 1);
    assert_unlocated(&got[0]);
    assert_eq!(got[0]["notes"], json!([]));
    let message = got[0]["message"].as_str().unwrap();
    assert!(message.starts_with("workspace member ") && message.contains("missing-member")
        && message.contains("does not exist"), "{message}");
    assert_eq!(fs::read(config).unwrap(), manifest.as_bytes());
    assert!(fs::read_dir(scratch.0.join("temp")).unwrap().next().is_none());
}
