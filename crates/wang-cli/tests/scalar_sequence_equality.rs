#![cfg(windows)]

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
                std::env::temp_dir().join(format!("wang-scalar-seq-eq-{}-{n}", std::process::id()));
            match std::fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("create test directory: {err}"),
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
fn default_cranelift_pe_observes_the_same_scalar_sequence_equality_as_vm() {
    let scratch = Scratch::new();
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/scalar-sequence-equality.test.wang");
    let wang = env!("CARGO_BIN_EXE_wang");
    let vm = Command::new(wang).arg("run").arg(&source).output().unwrap();
    assert!(vm.status.success(), "{}", String::from_utf8_lossy(&vm.stderr));
    assert_eq!(vm.stdout, b"scalar sequence equality matched\n");
    assert!(vm.stderr.is_empty());

    let out = scratch.0.join("out");
    let compile = Command::new(wang)
        .arg("build")
        .arg(&source)
        .arg("--no-plugins")
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    assert!(compile.status.success(), "{}", String::from_utf8_lossy(&compile.stderr));
    let pack: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    let exe = out.join(pack["retention"]["image"]["file"].as_str().unwrap());
    let native = Command::new(exe).output().unwrap();
    assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));
    assert_eq!(native.stdout, vm.stdout);
    assert_eq!(native.stderr, vm.stderr);
}
