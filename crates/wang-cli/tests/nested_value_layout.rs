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
            let dir = std::env::temp_dir()
                .join(format!("wang-nested-layout-{}-{id}", std::process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create scratch directory: {e}"),
            }
        }
        panic!("no exclusive nested-layout test directory available");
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
        .creation_flags(0x0800_0000)
        .env_remove("WANG_AOT_CC")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn nested_layout_query_and_default_win64_pe_share_checked_shape() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    fs::write(
        dir.join("main.wang"),
        include_str!("../../../tests/nested-value-struct.test.wang"),
    )
    .unwrap();

    let inspect = wang(dir, &["layout", "main.wang", "--type", "Point", "--json"]);
    assert!(inspect.status.success(), "{inspect:?}");
    let json: Value = serde_json::from_slice(&inspect.stdout).unwrap();
    assert_eq!(json["format"], "wang-layout/1");
    assert_eq!(json["ok"], true);
    assert_eq!(json["scope"], "logical-value-data");
    let point = &json["types"][0];
    assert_eq!(point["size"], 12);
    assert_eq!(point["align"], 4);
    let pair = &point["fields"][0];
    assert_eq!(pair["name"], "xy");
    assert_eq!(pair["offset"], 0);
    assert_eq!(pair["size"], 8);
    assert_eq!(pair["align"], 4);
    assert_eq!(point["fields"][1]["name"], "z");
    assert_eq!(point["fields"][1]["offset"], 8);
    assert_eq!(point["fields"][1]["size"], 4);
    let inspect_pair = wang(dir, &["layout", "main.wang", "--type", "Pair", "--json"]);
    assert!(inspect_pair.status.success(), "{inspect_pair:?}");
    let json_pair: Value = serde_json::from_slice(&inspect_pair.stdout).unwrap();
    assert_eq!(
        pair["nested_layout_hash"],
        json_pair["types"][0]["layout_hash"]
    );

    let vm = wang(dir, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert!(vm.stderr.is_empty(), "{vm:?}");
    assert_eq!(vm.stdout, b"nested value layout checks passed\n");

    let build = wang(dir, &["build", "main.wang", "--no-plugins", "-o", "native"]);
    assert!(build.status.success(), "{build:?}");
    let out = dir.join("native");
    let pack: Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    let program = pack["retention"]["image"]["file"].as_str().unwrap();
    let runtime = Command::new(out.join(program))
        .creation_flags(0x0800_0000)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(runtime.status.success(), "{runtime:?}");
    assert_eq!(runtime.stdout, vm.stdout);
    assert_eq!(runtime.stderr, vm.stderr);
}
