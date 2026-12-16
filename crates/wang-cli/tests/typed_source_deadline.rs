#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Output,
    time::Duration,
};

#[allow(dead_code)]
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;
#[allow(dead_code)]
mod support;
#[path = "support/cold_deadline.rs"]
mod cold_deadline;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("typed-source-deadline"))
    }

    fn write_source(&self, capture: i32) {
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
    }

    fn call(&self, capture: i32, args: &[&str]) -> Output {
        self.write_source(capture);
        self.invoke(args)
    }

    fn invoke(&self, args: &[&str]) -> Output {
        let system = PathBuf::from(env::var_os("SystemRoot").unwrap());
        let mut vars = BTreeMap::<&str, OsString>::new();
        for key in ["HOME", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "TEMP", "TMP", "WANG_HOME"] {
            vars.insert(key, self.0.clone().into());
        }
        vars.insert("PATH", system.join("System32").into());
        vars.insert("SYSTEMROOT", system.clone().into());
        vars.insert("WINDIR", system.into());
        let mut block = Vec::new();
        for (key, value) in vars {
            block.extend(key.encode_utf16());
            block.push(b'=' as u16);
            block.extend(value.encode_wide());
            block.push(0);
        }
        block.push(0);

        // Every caller supplies fixed simple words: no shell or untrusted tail.
        let tail = args.join(" ");
        let mut cli = windows_job::Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
        cli.cwd = Some(&self.0);
        cli.tail = &tail;
        cli.environment = Some(&block);
        let capture = cli.capture(Some(Duration::from_secs(45))).unwrap();
        // The shared Image gate checks Job membership before resume and only
        // reports no issues after unforced exit/dual EOF with an empty Job.
        assert!(capture.issues.is_empty(), "{tail}: {:?}", capture.issues);
        Output {
            status: capture.status.expect("original CLI exit status"),
            stdout: capture.stdout,
            stderr: capture.stderr,
        }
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
