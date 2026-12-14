#![cfg(windows)]

use serde_json::Value;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("wang-float-rem-{}-{id}", std::process::id()));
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

#[test]
fn native_float_remainder_needs_neither_math_permission_nor_a_crt() {
    let scratch = Scratch::new();
    std::fs::write(
        scratch.0.join("wang.toml"),
        "[package]\nname = \"float-rem\"\nversion = \"1.0.0\"\nentry = \"main.wang\"\n\
         [modules]\nallow = [\"Io\"]\ndeny = [\"Math\"]\n",
    )
    .unwrap();
    std::fs::write(
        scratch.0.join("main.wang"),
        "fn rem(a: float64, b: float64) -> float64 { return a % b; }\n\
         fn main() { Io.Println(rem(-5.5, 2.0)); Io.Println(rem(-6.0, 3.0)); }\n",
    )
    .unwrap();

    let vm = Command::new(env!("CARGO_BIN_EXE_wang"))
        .arg("run")
        .arg(&scratch.0)
        .output()
        .unwrap();
    assert!(vm.status.success(), "{}", String::from_utf8_lossy(&vm.stderr));
    assert_eq!(vm.stdout, b"-1.5\n-0.0\n");

    let destination = scratch.0.join("out");
    let native = Command::new(env!("CARGO_BIN_EXE_wang"))
        .arg("build")
        .arg(&scratch.0)
        .arg("--no-plugins")
        .arg("-o")
        .arg(&destination)
        .output()
        .unwrap();
    assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));

    let bytes = std::fs::read(destination.join("wang.pack.json")).unwrap();
    let manifest: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(manifest["target"], "bin-aot");
    let image = &manifest["retention"]["image"];
    assert_eq!(image["imports"]["libraries"], serde_json::json!(["kernel32.dll"]));
    let domains = manifest["retention"]["pe_runtime"]["domains"].as_array().unwrap();
    assert!(!domains.iter().any(|domain| domain.to_string().to_lowercase().contains("math")));
    let output = Command::new(destination.join(image["file"].as_str().unwrap())).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.stdout, vm.stdout);
}
