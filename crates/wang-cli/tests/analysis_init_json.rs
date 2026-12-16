//! The real one-shot Windows CLI. Each case uses its own bounded Job.
#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use serde_json::Value;
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const REJECT: &str = include_str!("support/analysis_init_reject.wang");
const ACCEPT: &str = include_str!("support/analysis_init_accept.wang");
const FAIL: &str = r#"Panic("analysis initializer refused");"#;
const CLI: &str = env!("CARGO_BIN_EXE_wang");

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("wang-analysis-init-{}-{now}", std::process::id()));
        fs::create_dir(&path).unwrap();
        fs::create_dir(path.join("home")).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("reject.wang"));
        let _ = fs::remove_file(self.0.join("accept.wang"));
        let _ = fs::remove_dir(self.0.join("home"));
        let _ = fs::remove_dir(&self.0);
    }
}

fn analysis(scratch: &Scratch, name: &str, expected: i32) -> Value {
    let mut values = BTreeMap::<&str, OsString>::new();
    for key in ["SYSTEMROOT", "WINDIR"] {
        if let Some(value) = env::var_os(key) {
            values.insert(key, value);
        }
    }
    for key in ["TEMP", "TMP", "LOCALAPPDATA", "USERPROFILE", "WANG_HOME"] {
        values.insert(key, scratch.0.join("home").into());
    }
    let mut block = Vec::new();
    for (key, value) in values {
        block.extend(key.encode_utf16());
        block.push(b'=' as u16);
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);
    let tail = format!("analysis {name} --json");
    let mut image = windows_job::Image::new(Path::new(CLI));
    image.tail = &tail;
    image.cwd = Some(&scratch.0);
    image.environment = Some(&block);
    let capture = image.capture(Some(Duration::from_secs(15))).unwrap();
    assert!(capture.issues.is_empty(), "{:?}", capture.issues);
    assert_eq!(
        capture.status.and_then(|status| status.code()),
        Some(expected),
        "{tail}: {}",
        String::from_utf8_lossy(&capture.stderr),
    );
    serde_json::from_slice(&capture.stdout).unwrap_or_else(|err| {
        panic!(
            "{err}: expected one JSON document, got {:?}",
            String::from_utf8_lossy(&capture.stdout)
        )
    })
}

fn counts(report: &Value) -> Vec<(&str, u64)> {
    let mut rows = report["profile"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["name"].as_str().unwrap(),
                row["calls"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    rows.sort_unstable();
    rows
}

#[test]
fn one_shot_json_reports_checked_initializer_failure_without_running_main() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("reject.wang"), REJECT).unwrap();
    fs::write(scratch.0.join("accept.wang"), ACCEPT).unwrap();

    let denied = analysis(&scratch, "reject.wang", 1);
    assert_eq!(denied["format"], "wang-analysis/1");
    assert_eq!(denied["status"], "error");
    assert!(denied["exit_code"].is_null());
    assert!(denied["stack"].as_array().unwrap().is_empty());
    assert_eq!(denied["stdout"], "before \"startup\"\n");
    let error = denied["error"].as_str().unwrap();
    assert!(
        error.contains("startup") && error.contains("analysis initializer refused"),
        "{error}"
    );
    let detail = denied["error_detail"].as_str().unwrap();
    assert!(
        detail.contains("reject.wang") && detail.contains(FAIL) && detail.contains('^'),
        "{detail}"
    );
    assert_eq!(denied["calls"], 2);
    assert_eq!(
        counts(&denied),
        [("m0::emit_marker", 1), ("m0::initialize", 1)]
    );

    let accepted = analysis(&scratch, "accept.wang", 0);
    assert_eq!(accepted["format"], "wang-analysis/1");
    assert_eq!(accepted["status"], "exited");
    assert_eq!(accepted["exit_code"], 0);
    assert!(accepted["error"].is_null() && accepted["error_detail"].is_null());
    assert!(accepted["stack"].as_array().unwrap().is_empty());
    assert_eq!(accepted["stdout"], "before \"startup\"\nentered main\n");
    assert_eq!(accepted["calls"], 3);
    assert_eq!(
        counts(&accepted),
        [
            ("m0::emit_marker", 1),
            ("m0::initialize", 1),
            ("m0::main", 1)
        ]
    );
}
