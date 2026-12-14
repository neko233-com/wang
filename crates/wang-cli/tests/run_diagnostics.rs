#[allow(dead_code)]
mod support;

use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let dir = support::exclusive_temp_dir("run-diagnostics");
        for (name, source) in [
            ("bad.wang", "fn main() { let flag: bool = 17; }\n"),
            (
                "load.wang",
                "var n: int32 = 8 / 0;\nfn main() { Io.Println(99); }\n",
            ),
            (
                "runtime.wang",
                "fn fail() { Panic(\"诊断\"); }\nfn main() { Io.Println(23); fail(); }\n",
            ),
            (
                "exit.wang",
                "fn main() -> int32 { Io.Println(17); return 7; }\n",
            ),
        ] {
            fs::write(dir.join(name), source).unwrap();
        }
        Self(dir)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(&self.0)
            .arg("run")
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn one_record(out: &Output, stdout: &[u8]) -> Value {
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(out.stdout, stdout, "{out:?}");
    let stderr = std::str::from_utf8(&out.stderr).unwrap();
    assert!(stderr.ends_with('\n'), "{stderr:?}");
    let lines: Vec<_> = stderr.lines().collect();
    assert_eq!(lines.len(), 1, "{stderr:?}");
    let row: Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(row.as_object().unwrap().len(), 9, "{row:?}");
    assert_eq!(row["severity"], "error");
    row
}

#[test]
fn source_run_emits_only_jsonl_for_setup_and_check_failures() {
    let fixture = Fixture::new();
    let row = one_record(&fixture.run(&["bad.wang", "--error-format", "json"]), b"");
    assert_eq!(row["line"], 1);
    assert_eq!(
        Path::new(row["file"].as_str().unwrap())
            .file_name()
            .unwrap(),
        "bad.wang"
    );
    assert!(row["message"].as_str().unwrap().contains("bool"), "{row:?}");

    for (args, reason) in [
        (
            vec!["missing.wang", "--error-format", "json"],
            "missing.wang",
        ),
        (
            vec!["exit.wang", "--error-format", "json", "--profile", "absent"],
            "unknown module profile",
        ),
    ] {
        let row = one_record(&fixture.run(&args), b"");
        assert_eq!(row["file"], Value::Null, "{row:?}");
        assert!(row["message"].as_str().unwrap().contains(reason), "{row:?}");
    }
}

#[test]
fn source_run_preserves_jsonl_for_initialization_and_nested_runtime_failure() {
    let fixture = Fixture::new();
    let row = one_record(&fixture.run(&["load.wang", "--error-format", "json"]), b"");
    assert_eq!(row["line"], 1);
    assert!(
        row["message"]
            .as_str()
            .unwrap()
            .contains("division by zero"),
        "{row:?}"
    );

    let row = one_record(
        &fixture.run(&["runtime.wang", "--error-format", "json"]),
        b"23\n",
    );
    assert_eq!(row["line"], 1);
    assert!(row["message"].as_str().unwrap().contains("诊断"), "{row:?}");
    let notes = row["notes"].to_string();
    assert!(notes.contains("fail") && notes.contains("main"), "{row:?}");
}

#[test]
fn source_run_preserves_program_exit_status_and_default_text() {
    let fixture = Fixture::new();
    let program = fixture.run(&["exit.wang", "--error-format", "json"]);
    assert_eq!(program.status.code(), Some(7), "{program:?}");
    assert_eq!(program.stdout, b"17\n");
    assert!(program.stderr.is_empty(), "{program:?}");

    let text = fixture.run(&["runtime.wang"]);
    assert_eq!(text.status.code(), Some(1));
    assert_eq!(text.stdout, b"23\n");
    let stderr = String::from_utf8(text.stderr).unwrap();
    assert!(stderr.contains("error: runtime error: 诊断"), "{stderr:?}");
    assert!(stderr.ends_with("runtime error\n"), "{stderr:?}");
}
