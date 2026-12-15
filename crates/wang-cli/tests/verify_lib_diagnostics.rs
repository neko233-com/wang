//! Exercise the public read-only verifier with real, pre-enrolled Windows Jobs.
#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs};
use windows_job::{Capture, Image};

const CLI: &str = env!("CARGO_BIN_EXE_wang");
const ORIGINAL: &str = "pub fn answer() -> int64 { return 41; }\n";
const DIFFERENT: &str = "pub fn answer() -> int64 { return 42; }\n";
const DENIED: &str = "pub fn answer() -> int64 {\n    /*甲*/ Io.Println(17);\n    return 41;\n}\n";
const CANDIDATE: &str = "archives/candidate.wanglib";
const PACK: &str = "archives/candidate.pack.json";
const SIDECAR: &[u8] = b"{\"existing\":true}\n";
const LOCK: &[u8] = b"version = 1\n";

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        for file in [
            CANDIDATE, PACK, "project/wang.toml", "project/wang.lock",
            "project/main.wang", "project/leaf.wang",
        ] {
            let _ = fs::remove_file(self.0.join(file));
        }
        for dir in ["project", "archives", "temp"] {
            let _ = fs::remove_dir(self.0.join(dir));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn invoke(root: &Path, args: &str, expected: i32) -> Capture {
    let mut vars = BTreeMap::<&str, OsString>::new();
    for key in ["SYSTEMROOT", "WINDIR"] {
        if let Some(value) = env::var_os(key) {
            vars.insert(key, value);
        }
    }
    for key in ["TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA", "WANG_HOME"] {
        vars.insert(key, root.join("temp").into());
    }
    vars.insert("PATH", "".into());
    vars.insert("GIT_ALLOW_PROTOCOL", "none".into());
    let mut block = Vec::new();
    for (key, value) in vars {
        block.extend(key.encode_utf16());
        block.push(b'=' as u16);
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);

    let mut pid = None;
    let mut watch = |child, _exited, _stdout: &[u8], _stderr: &[u8]| {
        if let Some(previous) = pid {
            if child != previous {
                return Err(std::io::Error::other("unexpected Job root change"));
            }
        } else {
            pid = Some(child);
        }
        Ok(false)
    };
    let mut image = Image::new(Path::new(CLI));
    image.tail = args;
    image.cwd = Some(root);
    image.environment = Some(&block);
    image.watch = Some(&mut watch);
    let capture = image.capture(Some(Duration::from_secs(12))).unwrap();
    let code = capture.status.and_then(|status| status.code());
    eprintln!("verify-lib case={args:?} pid={} exit={code:?} stdout={:X} stderr={:X}",
        pid.expect("did not see a Job-scoped process"),
        Sha256::digest(&capture.stdout), Sha256::digest(&capture.stderr));
    assert!(capture.issues.is_empty(), "{:?}", capture.issues);
    assert_eq!(code, Some(expected), "{args}: {}", String::from_utf8_lossy(&capture.stderr));
    capture
}

fn document(capture: Capture, status: &str) -> Value {
    assert!(capture.stderr.is_empty(), "{:?}", capture.stderr);
    let stdout = std::str::from_utf8(&capture.stdout).unwrap();
    assert!(stdout.ends_with('\n') && stdout.lines().count() == 1, "{stdout:?}");
    let row: Value = serde_json::from_str(stdout).unwrap();
    assert_eq!(row["format"], "wang-verify-lib/1");
    assert_eq!(row["status"], status);
    assert_eq!(row["ok"], status == "match");
    row
}

#[test]
fn verify_lib_reports_reference_spans_without_decoding_or_writing_the_candidate() {
    let root = Scratch(support::exclusive_temp_dir("verify-lib-diagnostics"));
    for dir in ["project", "archives", "temp"] {
        fs::create_dir(root.0.join(dir)).unwrap();
    }
    let project = root.0.join("project");
    let root_source = "import \"leaf.wang\" as dep;\nfn main() -> int64 { return dep.answer(); }\n";
    let manifest = concat!(
        "[package]\nname='verify-diagnostic'\nentry='main.wang'\n",
        "[modules]\nallow=['Math']\n",
        "[build]\nbefore='absent-before.wang'\nafter='absent-after.wang'\n",
        "on_fail='absent-on-fail.wang'\n",
    );
    fs::write(project.join("wang.toml"), manifest).unwrap();
    fs::write(project.join("wang.lock"), LOCK).unwrap();
    fs::write(project.join("main.wang"), root_source).unwrap();
    let leaf = project.join("leaf.wang");
    fs::write(&leaf, ORIGINAL).unwrap();

    // Known local, single-package fixture; build() only checks the sources.
    // The ordinary encoder supplies a healthy candidate without launching a
    // build, hook, application or loader for the candidate.
    let build = wang_core::driver::build(&project).unwrap();
    let bytes = wang_core::wanglib::encode_for(&build, "server").unwrap();
    fs::write(root.0.join(CANDIDATE), &bytes).unwrap();
    fs::write(root.0.join(PACK), SIDECAR).unwrap();

    let query = "verify-lib archives/candidate.wanglib --source project --json";
    let matched = document(invoke(&root.0, query, 0), "match");
    assert_eq!(matched.as_object().unwrap().len(), 5);
    assert_eq!(matched["evidence"]["candidate"]["sha256"], format!("{:x}", Sha256::digest(&bytes)));
    assert_eq!(matched["evidence"]["candidate"], matched["evidence"]["expected"]);
    assert!(matched["error"].is_null());

    fs::write(&leaf, DIFFERENT).unwrap();
    let different = document(invoke(&root.0, query, 1), "different");
    assert_eq!(different.as_object().unwrap().len(), 5);
    assert_eq!(different["evidence"]["candidate"], matched["evidence"]["candidate"]);
    assert!(different["evidence"]["first_difference"].is_u64());
    assert!(different["error"].is_null());

    fs::write(&leaf, DENIED).unwrap();
    let failed = document(invoke(&root.0, query, 2), "unverified");
    assert_eq!(failed["failure_stage"], "reference_validation");
    assert!(failed["evidence"].is_null());
    let rows = failed["diagnostics"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{failed}");
    let row = &rows[0];
    let callee = "Io.Println";
    let start = DENIED.find(callee).unwrap();
    let line = DENIED.lines().nth(1).unwrap();
    let col = line.split_once(callee).unwrap().0.chars().count() + 1;
    assert_eq!(row["severity"], "error");
    assert_eq!(row["code"], "E_MODULE_DENIED");
    assert!(Path::new(row["file"].as_str().unwrap()).ends_with(Path::new("project/leaf.wang")));
    assert_eq!(row["line"], 2);
    assert_eq!(row["end_line"], 2);
    assert_eq!(row["column"], col);
    assert_eq!(row["end_column"], col + callee.len());
    assert_eq!(row["span"], json!({"start": start, "end": start + callee.len()}));
    let legacy = failed["error"].as_str().unwrap();
    assert!(legacy.contains(row["message"].as_str().unwrap()));

    let text = invoke(&root.0, "verify-lib archives/candidate.wanglib --source project", 2);
    assert!(text.stdout.is_empty());
    assert_eq!(text.stderr, format!("unverified: {}\n", legacy.trim_end()).as_bytes());

    fs::write(&leaf, ORIGINAL).unwrap();
    let missing = document(invoke(&root.0, "verify-lib archives/missing.wanglib --source project --json", 2),
        "unverified");
    assert_eq!(missing["failure_stage"], "candidate_read");
    assert_eq!(missing["diagnostics"], json!([]));
    assert!(missing["evidence"].is_null());
    assert!(missing["error"].is_string());

    assert_eq!(fs::read(root.0.join(CANDIDATE)).unwrap(), bytes);
    assert_eq!(fs::read(root.0.join(PACK)).unwrap(), SIDECAR);
    assert_eq!(fs::read(project.join("wang.lock")).unwrap(), LOCK);
    assert_eq!(fs::read_to_string(project.join("wang.toml")).unwrap(), manifest);
    assert_eq!(fs::read_to_string(project.join("main.wang")).unwrap(), root_source);
    assert_eq!(fs::read_to_string(&leaf).unwrap(), ORIGINAL);
    assert_eq!(fs::read_dir(project).unwrap().count(), 4);
    assert_eq!(fs::read_dir(root.0.join("archives")).unwrap().count(), 2);
    assert_eq!(fs::read_dir(root.0.join("temp")).unwrap().count(), 0);
}
