#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::{
    fs,
    io::ErrorKind,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        for n in 0..32 {
            let path = std::env::temp_dir().join(format!("wang-keywords-{}-{n}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create keyword scratch directory: {e}"),
            }
        }
        panic!("no exclusive keyword scratch directory available");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(exe: impl AsRef<Path>, cwd: &Path, args: &[&str]) -> Output {
    Command::new(exe.as_ref())
        .current_dir(cwd)
        .creation_flags(0x0800_0000)
        .env_remove("WANG_AOT_CC")
        .args(args)
        .output()
        .unwrap()
}

fn wang(dir: &Path, args: &[&str]) -> Output {
    run(env!("CARGO_BIN_EXE_wang"), dir, args)
}

#[test]
fn keyword_forms_and_contextual_names_execute_in_vm_and_default_pe() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    fs::write(
        dir.join("main.wang"),
        include_str!("../../../tests/l01-keyword-contract.wang"),
    )
    .unwrap();
    let vm = wang(dir, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"42\n43\n44\n15\n");
    assert!(vm.stderr.is_empty(), "{vm:?}");

    let build = wang(dir, &["build", "main.wang", "--no-plugins", "-o", "native"]);
    assert!(build.status.success(), "{build:?}");
    let out = dir.join("native");
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(manifest["target"], "bin-aot");
    assert!(manifest["retention"]["pe_runtime"].is_object(), "{manifest}");
    let image = out.join(manifest["retention"]["image"]["file"].as_str().unwrap());
    assert!(fs::read(&image).unwrap().starts_with(b"MZ"));
    let native = run(image, dir, &[]);
    assert!(native.status.success(), "{native:?}");
    assert_eq!(native.stdout, vm.stdout);
    assert_eq!(native.stderr, vm.stderr);
}

#[test]
fn keyword_misuse_is_rejected_identically_before_execution_or_native_codegen() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    for (source, reason) in [
        (
            "fn main() { let async = 1; }",
            "expected variable name, found `async`",
        ),
        (
            "fn main() { let await = 1; }",
            "expected variable name, found `await`",
        ),
        (
            "fn worker() {} fn main() { go worker(); }",
            "expected `;` after expression; found identifier `worker`",
        ),
        (
            "fn value() -> int32 { return 1; } fn main() { let n = await value(); }",
            "`await` is only allowed inside an `async fn`",
        ),
        (
            "fn main() { let n: i32 = 1; }",
            "unknown type `i32`; use the full name `int32`",
        ),
        (
            "fn main() { let n: f64 = 1.0; }",
            "unknown type `f64`; use the full name `float64`",
        ),
    ] {
        fs::write(dir.join("main.wang"), source).unwrap();
        let vm = wang(dir, &["run", "main.wang"]);
        let native = wang(dir, &["build", "main.wang", "--no-plugins", "-o", "rejected"]);
        assert_eq!(vm.status.code(), Some(1), "{source}: {vm:?}");
        assert_eq!(native.status.code(), Some(1), "{source}: {native:?}");
        assert!(vm.stdout.is_empty() && native.stdout.is_empty());
        assert_eq!(vm.stderr, native.stderr, "{source}: {vm:?}, {native:?}");
        let text = std::str::from_utf8(&vm.stderr).unwrap();
        assert!(text.contains(reason), "{source}: {text}");
        assert!(!dir.join("rejected/wang.pack.json").exists());
    }
}
