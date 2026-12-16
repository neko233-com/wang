// The ordinary archive/AOT checker must refuse the exact source accepted by
// the sealed Win64 one-shot entry, rather than admitting an old bool Task.
#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

#[path = "support/fixture_process.rs"]
mod fixture_process;
#[allow(dead_code)]
mod support;

const SOURCE: &str = r#"
async fn echo(n: int32) -> int32 { return n; }
fn main() {
    let pending: Task<int32> = Task.Launch(echo, -2147483648);
    let result: int32 = await pending;
    Io.Println(result);
}
"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let path = support::exclusive_temp_dir(label);
        fs::write(path.join("entry.wang"), SOURCE).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // This is only the exclusive directory reserved by this fixture.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wang(dir: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wang"));
    command
        .current_dir(dir)
        .env_remove("WANG_SANDBOX")
        .env_remove("WANG_JOIN_STATS")
        .env_remove("WANG_AOT_TIMING")
        .env_remove("WANG_AOT_CC")
        .args(args);
    fixture_process::run(&mut command)
}

#[test]
fn exact_int32_typed_root_runs_on_source_and_refuses_archive_and_native() {
    let input = Scratch::new("typed-source-root");
    let source = wang(&input.0, &["run", "entry.wang"]);
    assert_eq!(source.status.code(), Some(0), "{source:?}");
    assert_eq!(source.stdout, b"-2147483648\n", "{source:?}");
    assert!(source.stderr.is_empty(), "{source:?}");

    for (label, args) in [
        (
            "archive",
            &["build-lib", "entry.wang", "-o", "refused.wanglib"][..],
        ),
        (
            "native",
            &["build", "entry.wang", "--no-plugins", "-o", "refused-bin"][..],
        ),
    ] {
        let input = Scratch::new(label);
        let refused = wang(&input.0, args);
        assert_eq!(refused.status.code(), Some(1), "{label}: {refused:?}");
        assert!(refused.stdout.is_empty(), "{label}: {refused:?}");
        let stderr = std::str::from_utf8(&refused.stderr).unwrap();
        assert!(stderr.contains("E_TYPED_TASK_EXECUTOR"), "{label}: {stderr}");
        assert!(
            stderr.contains("typed tasks require the checked one-shot source VM"),
            "{label}: {stderr}"
        );
        let mut entries: Vec<_> = fs::read_dir(&input.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        entries.sort_unstable();
        // Only the input and process helper captures may exist. In
        // particular no output dir, archive, PE, object or pack sidecar.
        assert_eq!(entries, ["entry.wang", "fixture.stderr", "fixture.stdout"], "{label}");
    }
}

#[test]
fn typed_source_respects_explicit_task_denial_before_effects() {
    let input = Scratch::new("typed-source-denied");
    let source = SOURCE.replace("fn main() {", "fn main() {\n    Io.Println(\"before-launch\");");
    assert!(source.contains("before-launch"));
    fs::write(input.0.join("entry.wang"), source).unwrap();

    let manifest = input.0.join("wang.toml");
    let policy = "[package]\nname='typed-policy-fixture'\nversion='0.1.0'\nentry='entry.wang'\n[modules]\nallow=['Io','Task']\n";
    fs::write(&manifest, policy).unwrap();
    let allowed = wang(&input.0, &["run", "."]);
    assert_eq!(allowed.status.code(), Some(0), "{allowed:?}");
    assert_eq!(allowed.stdout, b"before-launch\n-2147483648\n", "{allowed:?}");
    assert!(allowed.stderr.is_empty(), "{allowed:?}");

    fs::write(&manifest, format!("{policy}deny=['Task']\n")).unwrap();
    let denied = wang(&input.0, &["run", "."]);
    assert_eq!(denied.status.code(), Some(1), "{denied:?}");
    assert!(denied.stdout.is_empty(), "source ran before Task denial: {denied:?}");
    let stderr = std::str::from_utf8(&denied.stderr).unwrap();
    assert!(stderr.contains("[E_MODULE_DENIED] builtin module \x60Task\x60 is disabled by the project module policy"), "{stderr}");
    assert!(!stderr.contains("E_TYPED_TASK_EXECUTOR"), "wrong executor lane: {stderr}");
}
