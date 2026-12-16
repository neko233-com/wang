#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::{fs, path::PathBuf, process::{Command, Output}};

#[path = "support/fixture_process.rs"]
mod fixture_process;
#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("typed-source-deadline"))
    }

    fn call(&self, capture: i32, args: &[&str]) -> Output {
        let source = format!(r#"
async fn echo(n: int32) -> int32 {{
    let deadline: Task = Task.AfterMs(n);
    let ready: bool = await deadline.Join();
    Assert(ready);
    return n;
}}
fn main() {{
    let pending: Task<int32> = Task.Launch(echo, {capture});
    let result: int32 = await pending;
    Io.Println(result);
}}
"#);
        fs::write(self.0.join("main.wang"), source).unwrap();
        let mut cli = Command::new(env!("CARGO_BIN_EXE_wang"));
        cli.current_dir(&self.0).args(args)
            .env_remove("WANG_SANDBOX").env_remove("WANG_JOIN_STATS");
        fixture_process::run(&mut cli)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn one_json_error(output: &Output, code: &str) {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let stderr = std::str::from_utf8(&output.stderr).unwrap();
    let mut lines = stderr.lines();
    let row: serde_json::Value = serde_json::from_str(lines.next().expect("typed diagnostic")).unwrap();
    assert_eq!(row["code"], code, "{output:?}");
    assert!(lines.next().is_none(), "{output:?}");
}

#[test]
fn stock_fresh_source_deadline_runs_and_rejects_failed_capture() {
    let scratch = Scratch::new();
    let output = scratch.call(7, &["run", "main.wang"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, b"7\n", "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");

    let json = ["run", "main.wang", "--error-format", "json"];
    one_json_error(&scratch.call(-1, &json), "E_TYPED_TASK_FAILED");
    // This is a valid 60-second timer under the stock root's independent
    // two-second observation and bounded cleanup, not an invalid delay,
    // forced-expiry flag, sentinel, or probe. The fixture process's own
    // 45-second ceiling is below natural timer completion; rc1 with only
    // timeout, no continuation output, and no cleanup debt is required.
    one_json_error(&scratch.call(60_000, &json), "E_TYPED_TASK_TIMEOUT");
}

#[test]
fn stock_source_deadline_never_falls_back_to_unsupported_roles() {
    let scratch = Scratch::new();
    for args in [
        &["check", "main.wang", "--error-format", "json"][..],
        &["run", "main.wang", "--watch"][..],
    ] {
        let output = scratch.call(7, args);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("E_TYPED_TASK_EXECUTOR"),
            "{args:?}: {output:?}");
    }

    // A directly named file still inherits the enclosing package's default
    // ceiling. No --profile is needed for these denials to take effect.
    for allowed in ["'Io'", "'Task'"] {
        fs::write(scratch.0.join("wang.toml"), format!(
            "[package]\nname='deadline-policy'\nversion='0.1.0'\nentry='main.wang'\n[modules]\nallow=[{allowed}]\n"
        )).unwrap();
        let output = scratch.call(7, &["run", "main.wang", "--error-format", "json"]);
        assert_eq!(output.status.code(), Some(1), "{allowed}: {output:?}");
        assert!(output.stdout.is_empty(), "{allowed}: {output:?}");
        let stderr = std::str::from_utf8(&output.stderr).unwrap();
        let diagnostics: Vec<serde_json::Value> = stderr.lines()
            .map(|line| serde_json::from_str(line).unwrap()).collect();
        let denied = if allowed == "'Io'" { "Task" } else { "Io" };
        assert!(diagnostics.iter().any(|d| d["code"] == "E_MODULE_DENIED"
            && d["message"].as_str().is_some_and(|message| message.contains(denied))), "{stderr}");
    }
}
