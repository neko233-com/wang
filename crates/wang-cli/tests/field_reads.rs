#![cfg(windows)]

use serde_json::Value;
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
                std::env::temp_dir().join(format!("wang-field-read-{}-{id}", std::process::id()));
            match std::fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("cannot create test directory: {err}"),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn wang() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wang"))
}

fn build(source: &Path, out: &Path, prune: bool) -> Output {
    let mut command = wang();
    command.arg("build-bin").arg(source).arg("--no-plugins").arg("-o").arg(out);
    if prune {
        command.arg("--prune=unused");
    }
    command.output().unwrap()
}

#[test]
fn field_reads_preserve_effects_aliases_identity_and_physical_pruning() {
    let scratch = Scratch::new();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/checked-fields.test.wang");
    let expected = b"class a\n31\nclass b\n61\nrecord\n-7\n2.5\n7\n90\n14\n30\nclass a\n36\n91\n";
    let vm = wang().arg("run").arg(&source).output().unwrap();
    assert!(vm.status.success(), "{}", String::from_utf8_lossy(&vm.stderr));
    assert_eq!(vm.stdout, expected);
    assert!(vm.stderr.is_empty());

    let query = wang().arg("ir").arg(&source).arg("--json").output().unwrap();
    assert!(query.status.success(), "{}", String::from_utf8_lossy(&query.stderr));
    let view: Value = serde_json::from_slice(&query.stdout).unwrap();
    assert_eq!(view["format"], "wang-ir/1");
    assert_eq!(view["stage"], "checked-statement-cfg");
    assert_eq!(view["executable"], false);

    let marker = b"field-prune-marker-21f4036d";
    for prune in [false, true] {
        let out = scratch.0.join(if prune { "trim" } else { "full" });
        let built = build(&source, &out, prune);
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let manifest: Value =
            serde_json::from_slice(&std::fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
        assert_eq!(manifest["target"], "bin-aot");

        let retention = &manifest["retention"];
        let modules = retention["modules"].as_array().unwrap();
        for file in ["first.wang", "second.wang", "unused.wang"] {
            let entry = modules.iter()
                .find(|item| item["file"].as_str().is_some_and(|path| path.ends_with(file)))
                .unwrap_or_else(|| panic!("missing {file}"));
            assert_eq!(entry["excluded"], prune && file == "unused.wang");
        }
        let exe = out.join(retention["image"]["file"].as_str().unwrap());
        let bytes = std::fs::read(&exe).unwrap();
        assert_eq!(bytes.windows(marker.len()).any(|window| window == marker), !prune);
        let native = Command::new(exe).output().unwrap();
        assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));
        assert_eq!(native.stdout, vm.stdout);
        assert_eq!(native.stderr, vm.stderr);
    }
}

#[test]
fn pruned_qualified_fields_are_not_materialized_by_native_lowering() {
    let scratch = Scratch::new();
    let source = scratch.0.join("main.wang");
    std::fs::write(
        scratch.0.join("unused.wang"),
        "pub enum Tag { Ready = 7 } pub let Total: int = 13;",
    )
    .unwrap();
    for (access, reason) in [
        ("unused.Tag.Ready", "enum constant cannot be compiled"),
        ("unused.Total", "reference to global"),
    ] {
        std::fs::write(
            &source,
            format!("import \"unused.wang\" as unused; fn main() {{ Io.Println({access}); }}"),
        )
        .unwrap();
        let out = scratch.0.join("out");
        let built = build(&source, &out, true);
        assert!(!built.status.success());
        let message = String::from_utf8_lossy(&built.stderr);
        assert!(message.contains("module `unused` is pruned from the product") && message.contains(reason), "{message}");
        assert!(!out.join("wang.pack.json").exists());
    }
}
