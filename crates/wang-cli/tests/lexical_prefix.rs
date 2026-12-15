#![cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_env = "musl", target_arch = "x86_64")
))]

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
                std::env::temp_dir().join(format!("wang-lexical-prefix-{}-{id}", std::process::id()));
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

fn wang() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wang"))
}

fn build(source: &Path, out: &Path, prune: bool) -> Output {
    let mut command = wang();
    command.env("WANG_RETENTION_DETAILS", "1").arg("build-bin").arg(source)
        .arg("--no-plugins").arg("-o").arg(out);
    if prune {
        command.arg("--prune=unused");
    }
    command.output().unwrap()
}

fn function<'a>(retention: &'a Value, suffix: &str) -> &'a Value {
    retention["functions"].as_array().unwrap().iter()
        .find(|item| item["key"].as_str().is_some_and(|key| key.ends_with(suffix)))
        .unwrap_or_else(|| panic!("missing retention for {suffix}"))
}

#[test]
fn native_removes_false_roots_without_losing_live_operands_or_cleanup() {
    let scratch = Scratch::new();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/checked-lexical-prefix.test.wang");
    let expected = b"live initializer\nreturn\nscope\nlive return operand\n73\n19\n20\n119\nend\n";
    let vm = wang().arg("run").arg(&source).output().unwrap();
    assert!(vm.status.success(), "{}", String::from_utf8_lossy(&vm.stderr));
    assert_eq!(vm.stdout, expected);
    assert!(vm.stderr.is_empty());

    let module_marker = b"excluded-lexical-module-491bd864";
    let function_marker = b"unreachable-function-marker-2238df79";
    for prune in [false, true] {
        let out = scratch.0.join(if prune { "trim" } else { "full" });
        let compiled = build(&source, &out, prune);
        assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
        let manifest: Value =
            serde_json::from_slice(&std::fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
        assert_eq!(manifest["target"], "bin-aot");
        let report = &manifest["retention"];
        let dead = function(report, "::Trace");
        assert_eq!(dead["reason"], if prune { "excluded" } else { "unreachable" });
        assert_eq!(dead["object_defined"], false);
        assert_eq!(function(report, "::Initialize")["reason"], "initializer");
        assert_eq!(function(report, "::ReturnValue")["reason"], "caller");

        let image = out.join(report["image"]["file"].as_str().unwrap());
        let bytes = std::fs::read(&image).unwrap();
        #[cfg(windows)]
        assert!(bytes.starts_with(b"MZ"), "expected a linked PE image");
        #[cfg(target_os = "linux")]
        assert!(bytes.starts_with(b"\x7fELF"), "expected a linked ELF image");
        assert_eq!(bytes.windows(module_marker.len()).any(|w| w == module_marker), !prune);
        assert!(!bytes.windows(function_marker.len()).any(|w| w == function_marker));
        let native = Command::new(image).output().unwrap();
        assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));
        assert_eq!(native.stdout, vm.stdout);
        assert_eq!(native.stderr, vm.stderr);
    }
}

#[test]
fn potentially_live_branch_return_operand_and_initializer_edges_still_refuse_pruning() {
    let scratch = Scratch::new();
    let source = scratch.0.join("main.wang");
    std::fs::write(scratch.0.join("unused.wang"), "pub fn Trace() -> int { return 8; }").unwrap();
    for code in [
        "fn f(flag: bool) { if (flag) { return; } unused.Trace(); } fn main() { f(true); }",
        "fn f() -> int { return unused.Trace(); } fn main() { Io.Println(f()); }",
        "let VALUE: int = unused.Trace(); fn main() { Io.Println(VALUE); }",
    ] {
        let full = format!("import \"unused.wang\" as unused; {code}");
        std::fs::write(&source, full).unwrap();
        let out = scratch.0.join("out");
        let compiled = build(&source, &out, true);
        assert!(!compiled.status.success(), "{code}");
        let error = String::from_utf8_lossy(&compiled.stderr);
        assert!(error.contains("pruned from the product") && error.contains("::Trace"), "{error}");
        assert!(!out.join("wang.pack.json").exists());
    }
}
