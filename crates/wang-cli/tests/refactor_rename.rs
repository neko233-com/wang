#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

// Gate this real CLI fixture inside its independently owned outer Job too.
#[allow(dead_code)]
mod support;
#[allow(dead_code)]
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use std::{fs, path::{Path, PathBuf}, time::Duration};
use windows_job::{Capture, Image};

use serde_json::Value;
use sha2::{Digest, Sha256};

const MANIFEST: &str = "[package]\nname = \"refactor-fixture\"\nentry = \"main.wang\"\n";
const MAIN: &str = concat!(
    "import \"util.wang\" as logic;\r\nimport \"other.wang\" as other;\r\n",
    "// 🌱 Refresh is not a use\r\n",
    "fn main() { let label = \"é🌱 Refresh\"; Io.Println(logic.Refresh() + other.Refresh()); }\r\n",
);
const UTIL: &str = "fn Refresh() -> int32 { return 7; }\r\nfn again() -> int32 { return Refresh(); }\r\n";
const OTHER: &str = "fn Refresh() -> int32 { return 8; }\r\n";

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        for relative in ["wang.toml", "main.wang", "util.wang", "other.wang"] {
            let _ = fs::remove_file(self.0.join(relative));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn run(fixture: &Fixture, from: &str, offset: usize, name: &str, pin: Option<&str>) -> Capture {
    // The Windows Job helper takes an argument tail. All fixture arguments
    // are exact safe ASCII words (file/name/digest), never arbitrary paths.
    let safe_word = |word: &str| !word.is_empty() && word.bytes().all(|byte|
        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_')
    );
    assert!(safe_word(from) && safe_word(name) && pin.is_none_or(safe_word));
    let mut tail = format!("refactor rename . --file {from} --at-byte {offset} --to {name}");
    if let Some(pin) = pin {
        tail.push_str(" --expect-snapshot ");
        tail.push_str(pin);
    }
    let mut invocation = Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
    invocation.cwd = Some(&fixture.0);
    invocation.tail = &tail;
    invocation.capture_native_test(Duration::from_secs(20)).expect("owned refactor CLI")
}

fn parse(out: Capture, code: i32) -> Value {
    assert!(out.issues.is_empty(), "refactor CLI ownership issues: {:?}", out.issues);
    assert_eq!(out.status.and_then(|status| status.code()), Some(code), "stderr: {:?}", out.stderr);
    assert!(out.stderr.is_empty(), "stderr: {:?}", out.stderr);
    let output = String::from_utf8(out.stdout).unwrap();
    assert_eq!(output.lines().count(), 1);
    serde_json::from_str(&output).unwrap()
}

#[test]
fn checked_rename_plan_keeps_aliases_and_unrelated_bindings_across_raw_byte_files() {
    let fixture = Fixture(support::exclusive_temp_dir("checked-refactor-rename"));
    for (path, bytes) in [("wang.toml", MANIFEST), ("main.wang", MAIN), ("util.wang", UTIL), ("other.wang", OTHER)] {
        fs::write(fixture.0.join(path), bytes).unwrap();
    }
    let position = MAIN.find("logic.Refresh").unwrap() + "logic.".len();
    let result = parse(run(&fixture, "main.wang", position, "Reload", None), 0);
    assert_eq!(result["format"], "wang-refactor-rename/1");
    assert_eq!(result["ok"], true);
    let plan = &result["plan"];
    assert_eq!(plan["scope"], "checked-local-file-import-graph");
    assert_eq!(plan["declaration_file"], "util.wang");
    assert_eq!(plan["declaration_start"], 3);
    assert_eq!(plan["declaration_end"], 10);
    let pin = plan["snapshot_sha256"].as_str().unwrap();
    assert_eq!(pin.len(), 64);
    let files = plan["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    for (row, path, source, starts) in [
        (&files[0], "main.wang", MAIN, vec![position]),
        (&files[1], "util.wang", UTIL, vec![3, UTIL.rfind("Refresh").unwrap()]),
    ] {
        assert_eq!(row["path"], path);
        assert_eq!(row["base_sha256"], format!("{:x}", Sha256::digest(source.as_bytes())));
        let edits = row["edits"].as_array().unwrap();
        assert_eq!(edits.len(), starts.len());
        let mut patched = source.to_owned();
        for (edit, start) in edits.iter().zip(starts).rev() {
            assert_eq!(edit["start"], start);
            assert_eq!(edit["end"], start + "Refresh".len());
            assert_eq!(edit["old"], "Refresh");
            assert_eq!(edit["replacement"], "Reload");
            patched.replace_range(start..start + "Refresh".len(), "Reload");
        }
        assert_eq!(row["result_sha256"], format!("{:x}", Sha256::digest(patched.as_bytes())));
        if path == "main.wang" {
            assert!(patched.contains("logic.Reload() + other.Refresh()") && patched.contains("é🌱 Refresh"));
        }
    }
    assert_eq!(parse(run(&fixture, "util.wang", 3, "Reload", Some(pin)), 0), result);
    let occupied = parse(run(&fixture, "main.wang", position, "again", Some(pin)), 1);
    assert!(occupied["plan"].is_null());
    assert_eq!(occupied["diagnostics"][0]["code"], "E_REFACTOR_NAME");
    let split = MAIN.find('🌱').unwrap() + 1;
    assert_eq!(parse(run(&fixture, "main.wang", split, "Reload", None), 1)["diagnostics"][0]["code"], "E_REFACTOR_SITE");
    for (path, source) in [("wang.toml", MANIFEST), ("main.wang", MAIN), ("util.wang", UTIL), ("other.wang", OTHER)] {
        assert_eq!(fs::read(fixture.0.join(path)).unwrap(), source.as_bytes());
    }

    let changed_visibility = parse(run(&fixture, "main.wang", position, "reload", Some(pin)), 1);
    assert!(changed_visibility["plan"].is_null());
    assert_eq!(changed_visibility["diagnostics"][0]["code"], "E_REFACTOR_OVERLAY");

    fs::write(fixture.0.join("util.wang"), format!("{UTIL}fn value() {{ let callback = Refresh; }}\r\n")).unwrap();
    let indirect = parse(run(&fixture, "main.wang", position, "Reload", None), 1);
    assert!(indirect["plan"].is_null());
    assert_eq!(indirect["diagnostics"][0]["code"], "E_REFACTOR_SCOPE");
    fs::write(fixture.0.join("util.wang"), UTIL.as_bytes()).unwrap();

    // The checker does not register uninstantiated generic class methods.
    // Their possible old binding still prevents a partial rename plan.
    fs::write(fixture.0.join("util.wang"), format!(
        "{UTIL}class Dormant<T> {{ readonly item: T; fn Use() -> int32 {{ return Refresh(); }} }}\r\n"
    )).unwrap();
    let dormant = parse(run(&fixture, "main.wang", position, "Reload", None), 1);
    assert!(dormant["plan"].is_null());
    assert_eq!(dormant["diagnostics"][0]["code"], "E_REFACTOR_SCOPE");
    fs::write(fixture.0.join("util.wang"), UTIL.as_bytes()).unwrap();

    fs::write(fixture.0.join("main.wang"), format!(
        "{MAIN}class Dormant<T> {{ readonly item: T; fn Use() -> int32 {{ return logic.Refresh(); }} }}\r\n"
    )).unwrap();
    let dormant_alias = parse(run(&fixture, "main.wang", position, "Reload", None), 1);
    assert!(dormant_alias["plan"].is_null());
    assert_eq!(dormant_alias["diagnostics"][0]["code"], "E_REFACTOR_SCOPE");
    fs::write(fixture.0.join("main.wang"), MAIN.as_bytes()).unwrap();

    fs::write(fixture.0.join("other.wang"), format!("{OTHER}// unrelated edit\r\n")).unwrap();
    let stale = parse(run(&fixture, "main.wang", position, "Reload", Some(pin)), 1);
    assert_eq!(stale["diagnostics"][0]["code"], "E_REFACTOR_STALE");
    assert!(stale["plan"].is_null());
}
