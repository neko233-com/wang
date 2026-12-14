#![cfg(windows)]

use serde_json::Value;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("wang-fallible-stmt-{}-{n}", std::process::id()));
            match std::fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("create scratch directory: {err}"),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn checked_fallible_statements_compile_and_keep_the_parent_alive() {
    let scratch = Scratch::new();
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fallible-checked-statements.test.wang");
    let wang = env!("CARGO_BIN_EXE_wang");
    let vm = Command::new(wang).arg("run").arg(&source).output().unwrap();
    assert!(vm.status.success(), "{}", String::from_utf8_lossy(&vm.stderr));
    assert_eq!(vm.stdout, b"21\nparent completed\n");
    assert!(vm.stderr.is_empty());

    let out = scratch.0.join("out");
    let built = Command::new(wang)
        .arg("build-bin")
        .arg(&source)
        .arg("--no-plugins")
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let pack: Value =
        serde_json::from_slice(&std::fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    let image = out.join(pack["retention"]["image"]["file"].as_str().unwrap());
    let native = Command::new(image).output().unwrap();
    assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));
    assert_eq!(native.stdout, vm.stdout);
    assert_eq!(native.stderr, vm.stderr);
}
