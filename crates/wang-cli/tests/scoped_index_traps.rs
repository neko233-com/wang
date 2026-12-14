#![cfg(windows)]

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        loop {
            let id = N.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("wang-index-trap-{}-{id}", std::process::id()));
            match std::fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("create scratch dir: {err}"),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(source: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang")).arg("run").arg(source).output().unwrap()
}

fn build(source: &Path, out: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .arg("build")
        .arg(source)
        .arg("--no-plugins")
        .arg("-o")
        .arg(out)
        .output()
        .unwrap()
}

fn native(source: &Path, out: &Path) -> Output {
    let compiled = build(source, out);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(manifest["target"], "bin-aot");
    let exe = manifest["retention"]["image"]["file"].as_str().unwrap();
    Command::new(out.join(exe)).output().unwrap()
}

#[test]
fn standalone_scoped_bounds_failures_emit_once_and_leave_the_parent_running() {
    let scratch = Scratch::new();
    let source = scratch.0.join("main.wang");
    std::fs::write(&source, include_str!("../../../tests/index-task-traps.test.wang")).unwrap();
    let vm = run(&source);
    let compiled = native(&source, &scratch.0.join("out"));
    for (backend, output) in [("VM", vm), ("Cranelift PE", compiled)] {
        assert!(output.status.success(), "{backend}: {}", String::from_utf8_lossy(&output.stderr));
        assert_eq!(output.stdout, b"parent completed\n", "{backend}");
        assert_eq!(
            output.stderr,
            b"wang: task panic: array index out of bounds\n\
              wang: task panic: array index out of bounds\n\
              wang: task panic: array index out of bounds\n\
              wang: task panic: array index out of bounds\n\
              wang: task panic: byte[] index out of bounds\n\
              wang: task panic: memview index out of bounds\n",
            "{backend}"
        );
    }
}

#[test]
fn the_same_helper_uses_the_ordinary_getter_outside_opt_in_tasks() {
    let scratch = Scratch::new();
    let source = scratch.0.join("main.wang");
    std::fs::write(&source, r#"
fn read(index: int) -> int { let data: [int] = [7, 9]; return data[index]; }
fn worker(index: int) { Io.Println(read(index)); }
fn fallible_entry(index: int) { let task = Task.LaunchFallible(worker, index); task.Join(); }
fn main() { worker(-1); Io.Println("unreachable"); }
"#).unwrap();
    let vm = run(&source);
    let compiled = native(&source, &scratch.0.join("out"));
    assert_eq!(vm.status.code(), Some(1));
    assert_eq!(compiled.status.code(), Some(1));
    assert!(vm.stdout.is_empty() && compiled.stdout.is_empty());
    let vm_stderr = String::from_utf8_lossy(&vm.stderr);
    assert!(vm_stderr.contains("array index -1 out of bounds (length 2)"), "{vm_stderr}");
    assert!(!vm_stderr.contains("task panic"));
    assert_eq!(compiled.stderr, b"wang: get index out of bounds\n");
}

#[test]
fn fallible_tasks_do_not_grant_indexing_of_opaque_storage() {
    let scratch = Scratch::new();
    let source = scratch.0.join("main.wang");
    std::fs::write(&source, r#"
fn worker(index: int) { let opaque: any = [7, 9]; Io.Println(opaque[index]); }
fn main() { let task = Task.LaunchFallible(worker, 0); task.Join(); }
"#).unwrap();
    let out = scratch.0.join("out");
    for result in [run(&source), build(&source, &out)] {
        assert!(!result.status.success());
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(stderr.contains("cannot index a value of type `any`"), "{stderr}");
    }
    assert!(!out.join("wang.pack.json").exists());
}
