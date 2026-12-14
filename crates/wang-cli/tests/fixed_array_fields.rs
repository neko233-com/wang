#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use serde_json::Value;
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
                std::env::temp_dir().join(format!("wang-inline-array-{}-{id}", std::process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create fixed field scratch directory: {e}"),
            }
        }
        panic!("no exclusive fixed field directory available");
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(path: impl AsRef<Path>, dir: &Path, args: &[&str]) -> Output {
    Command::new(path.as_ref())
        .current_dir(dir)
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
fn checked_inline_fields_report_exact_layout_and_run_in_vm_and_win64_pe() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    fs::write(
        dir.join("main.wang"),
        include_str!("../../../tests/fixed-value-array-fields.test.wang"),
    )
    .unwrap();
    let layout = wang(dir, &["layout", "main.wang", "--type", "Row", "--json"]);
    assert!(layout.status.success(), "{layout:?}");
    let json: Value = serde_json::from_slice(&layout.stdout).unwrap();
    assert_eq!(json["format"], "wang-layout/1");
    assert_eq!(json["ok"], true);
    let row = &json["types"][0];
    assert_eq!(row["size"], 12);
    assert_eq!(row["align"], 4);
    assert_eq!(row["fields"][0]["offset"], 0);
    assert_eq!(row["fields"][0]["size"], 8);
    assert_eq!(row["fields"][0]["align"], 4);
    assert_eq!(row["fields"][0]["type_id"], "fixed-array<float32,2>");
    assert_eq!(row["fields"][1]["offset"], 8);
    assert_eq!(row["fields"][1]["size"], 4);

    let vm = wang(dir, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"fixed array field checks passed\n");
    assert!(vm.stderr.is_empty(), "{vm:?}");
    let build = wang(dir, &["build", "main.wang", "--no-plugins", "-o", "native"]);
    assert!(build.status.success(), "{build:?}");
    let out = dir.join("native");
    let pack: Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    let binary = out.join(pack["retention"]["image"]["file"].as_str().unwrap());
    let native = run(binary, dir, &[]);
    assert!(native.status.success(), "{native:?}");
    assert_eq!(native.stdout, vm.stdout);
    assert_eq!(native.stderr, vm.stderr);
}
