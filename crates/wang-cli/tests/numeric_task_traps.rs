#![cfg(windows)]

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("wang-task-num-{}-{id}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create scratch dir: {error}"),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run_vm(source: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang")).arg("run").arg(source).output().unwrap()
}

fn run_native(source: &Path, out: &Path) -> Output {
    let build = Command::new(env!("CARGO_BIN_EXE_wang"))
        .arg("build")
        .arg(source)
        .arg("--no-plugins")
        .arg("-o")
        .arg(out)
        .output()
        .unwrap();
    assert!(build.status.success(), "{}", String::from_utf8_lossy(&build.stderr));
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(manifest["target"], "bin-aot");
    let image = manifest["retention"]["image"]["file"].as_str().unwrap();
    Command::new(out.join(image)).output().unwrap()
}

#[test]
fn standalone_numeric_task_failures_match_without_killing_the_parent() {
    let scratch = Scratch::new();
    let source = scratch.0.join("main.wang");
    std::fs::write(&source, include_str!("../../../tests/numeric-task-traps.test.wang")).unwrap();
    let vm = run_vm(&source);
    let native = run_native(&source, &scratch.0.join("out"));
    for (label, output) in [("VM", vm), ("native", native)] {
        assert!(output.status.success(), "{label}: {}", String::from_utf8_lossy(&output.stderr));
        assert_eq!(output.stdout, b"parent completed\n", "{label}");
        assert_eq!(
            output.stderr,
            b"wang: task panic: division by zero\n\
              wang: task panic: division by zero\n\
              wang: task panic: cannot compare NaN\n",
            "{label}",
        );
    }
}

#[test]
fn the_same_reachable_numeric_helper_is_not_recovered_by_main() {
    let scratch = Scratch::new();
    let source = scratch.0.join("main.wang");
    std::fs::write(&source, r#"
fn div(value: int) -> int { return 40 / value; }
fn worker(value: int) { Io.Println(div(value)); }
fn fallible_entry(value: int) { let task = Task.LaunchFallible(worker, value); task.Join(); }
fn main() { worker(0); Io.Println("unreachable"); }
"#).unwrap();
    let vm = run_vm(&source);
    let native = run_native(&source, &scratch.0.join("out"));
    for (label, output) in [("VM", vm), ("native", native)] {
        assert_eq!(output.status.code(), Some(1), "{label}");
        assert!(output.stdout.is_empty(), "{label}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("division by zero"), "{label}: {stderr}");
        assert!(!stderr.contains("task panic"), "{label}: {stderr}");
    }
}

#[test]
fn legacy_task_launch_keeps_its_existing_backend_failure_behavior() {
    let scratch = Scratch::new();
    let source = scratch.0.join("main.wang");
    std::fs::write(&source, r#"
fn div(value: int) -> int { return 40 / value; }
fn worker(value: int) { Io.Println(div(value)); }
fn fallible_entry(value: int) { let task = Task.LaunchFallible(worker, value); task.Join(); }
fn main() {
    let legacy = Task.Launch(worker, 0);
    Io.Println(legacy.Join());
    Io.Println(legacy.IsFailed());
}
"#).unwrap();
    let vm = run_vm(&source);
    let native = run_native(&source, &scratch.0.join("out"));
    assert!(vm.status.success(), "{}", String::from_utf8_lossy(&vm.stderr));
    assert_eq!(vm.stdout, b"true\nfalse\n");
    assert_eq!(
        vm.stderr,
        b"[wang] coroutine `worker` failed: runtime error: division by zero\n"
    );
    assert_eq!(native.status.code(), Some(1));
    assert!(native.stdout.is_empty(), "{:?}", native.stdout);
    assert_eq!(native.stderr, b"wang: division by zero\n");
}
