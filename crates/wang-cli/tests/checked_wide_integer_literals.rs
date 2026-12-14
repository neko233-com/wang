#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::{
    fs,
    io::ErrorKind,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..32 {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("wang-wide-int-{}-{id}", std::process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create scratch directory: {e}"),
            }
        }
        panic!("no exclusive literal test directory available");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wang(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(cwd)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .env_remove("WANG_AOT_CC")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn wide_literals_run_in_vm_and_the_default_cranelift_pe() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    fs::write(
        dir.join("main.wang"),
        include_str!("../../../tests/checked-wide-integer-literals.test.wang"),
    )
    .unwrap();
    let vm = wang(dir, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert!(vm.stderr.is_empty(), "{vm:?}");
    assert_eq!(
        vm.stdout,
        b"18446744073709551615\n9223372036854775808\n-9223372036854775808\n-9223372036854775808\n"
    );

    let build = wang(dir, &["build", "main.wang", "--no-plugins", "-o", "native"]);
    assert!(build.status.success(), "{build:?}");
    let out = dir.join("native");
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    let program = pack["retention"]["image"]["file"].as_str().unwrap();
    let native = Command::new(out.join(program))
        .creation_flags(0x0800_0000)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(native.status.success(), "{native:?}");
    assert_eq!(native.stderr, vm.stderr);
    assert_eq!(native.stdout, vm.stdout);

    // The formatter must preserve the literal tokens, not reinterpret their bits.
    let check_format = wang(dir, &["format", "main.wang", "--check"]);
    assert!(check_format.status.success(), "{check_format:?}");
}
