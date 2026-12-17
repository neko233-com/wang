#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

// Run inside an outer owned Job, with each CLI under its own bounded Job.
#[allow(dead_code)]
mod support;
#[allow(dead_code)]
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use std::{fs, path::{Path, PathBuf}, time::Duration};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const MANIFEST: &str = "[package]\nname = \"uses-fixture\"\nentry = \"main.wang\"\n";
const MAIN: &str = concat!(
    "import \"util.wang\" as logic;\r\nimport \"other.wang\" as other;\r\n",
    "// 🌱 Score is not a use\r\n",
    "fn main() { let label = \"é🌱 Score\"; Io.Println(logic.Score() + other.Score()); }\r\n",
);
const UTIL: &str = "fn Score() -> int32 { return 7; }\r\nfn again() -> int32 { return Score(); }\r\n";
const OTHER: &str = "fn Score() -> int32 { return 8; }\r\n";
const FIXTURE_FILES: [(&str, &str); 4] = [("wang.toml", MANIFEST), ("main.wang", MAIN), ("util.wang", UTIL), ("other.wang", OTHER)];

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        for (relative, _) in FIXTURE_FILES {
            let _ = fs::remove_file(self.0.join(relative));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn run(fixture: &Fixture, file: &str, at: usize, pin: Option<&str>, exit: i32) -> Value {
    // Only these two test paths and an exact ASCII digest enter the
    // Windows owner helper's argument tail. There is no shell or PATH lookup.
    assert!(matches!(file, "main.wang" | "util.wang"));
    let mut tail = format!("refactor find-usages . --file {file} --at-byte {at}");
    if let Some(pin) = pin {
        assert!(pin.len() == 64 && pin.bytes().all(|b| b.is_ascii_hexdigit()));
        tail.push_str(" --expect-snapshot ");
        tail.push_str(pin);
    }
    let mut invocation = windows_job::Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
    invocation.cwd = Some(&fixture.0);
    invocation.tail = &tail;
    let out = invocation.capture_native_test(Duration::from_secs(20)).expect("owned usages CLI");
    assert!(out.issues.is_empty(), "ownership issues: {:?}", out.issues);
    assert_eq!(out.status.and_then(|status| status.code()), Some(exit));
    assert!(out.stderr.is_empty(), "unexpected stderr: {:?}", out.stderr);
    let output = String::from_utf8(out.stdout).unwrap();
    assert_eq!(output.lines().count(), 1);
    serde_json::from_str(&output).unwrap()
}

#[test]
fn checked_find_usages_prepares_fixed_token_ranges_without_planning_edits() {
    let fixture = Fixture(support::exclusive_temp_dir("checked-refactor-usages"));
    for (path, source) in FIXTURE_FILES {
        fs::write(fixture.0.join(path), source.as_bytes()).unwrap();
    }
    let at = MAIN.find("logic.Score").unwrap() + "logic.".len();
    let local = UTIL.rfind("Score").unwrap();
    let selected = run(&fixture, "main.wang", at, None, 0);
    assert_eq!(selected["format"], "wang-refactor-usages/1");
    assert_eq!(selected["ok"], true);
    let report = &selected["report"];
    assert_eq!(report["name"], "Score");
    assert_eq!(report["scope"], "checked-local-file-import-graph");
    assert_eq!(report["declaration"], json!({"path":"util.wang","start":3,"end":8}));
    assert_eq!(report["usages"], json!([
        {"path":"main.wang","start":at,"end":at+5},
        {"path":"util.wang","start":local,"end":local+5},
    ]));
    assert!(report.get("files").is_none() && report.get("replacement").is_none());
    assert_eq!(report["inputs"].as_array().unwrap().len(), 5);
    assert_eq!(report["inputs"][1]["path"], "other.wang");
    assert_eq!(report["inputs"][1]["sha256"], format!("{:x}", Sha256::digest(OTHER.as_bytes())));
    assert_eq!(report["inputs"][3], json!({"path":"wang.lock","sha256":null}));
    let pin = report["snapshot_sha256"].as_str().unwrap();
    assert_eq!(run(&fixture, "util.wang", 3, Some(pin), 0), selected);
    for (path, source) in FIXTURE_FILES {
        assert_eq!(fs::read(fixture.0.join(path)).unwrap(), source.as_bytes());
    }
    fs::write(fixture.0.join("other.wang"), format!("{OTHER}// unrelated edit\r\n")).unwrap();
    let stale = run(&fixture, "main.wang", at, Some(pin), 1);
    assert!(stale["report"].is_null());
    assert_eq!(stale["diagnostics"][0]["code"], "E_REFACTOR_STALE");
    fs::write(fixture.0.join("other.wang"), OTHER.as_bytes()).unwrap();
    fs::write(fixture.0.join("main.wang"), format!(
        "{MAIN}class Hidden<T> {{ readonly item: T; fn Use() -> int32 {{ return logic.Score(); }} }}\r\n"
    )).unwrap();
    let unresolved = run(&fixture, "main.wang", at, None, 1);
    assert!(unresolved["report"].is_null());
    assert_eq!(unresolved["diagnostics"][0]["code"], "E_REFACTOR_SCOPE");
}
