#![cfg(windows)]

use std::fmt::Write;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("wang-seq-eq-{}-{n}", std::process::id()));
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

fn run_vm(source: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .arg("run")
        .arg(source)
        .output()
        .unwrap()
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

fn assert_default_pe(scratch: &Scratch, source: &Path, expected: &[u8]) {
    let vm = run_vm(source);
    assert!(
        vm.status.success(),
        "{}",
        String::from_utf8_lossy(&vm.stderr)
    );
    assert_eq!(vm.stdout, expected);
    assert!(vm.stderr.is_empty());

    let out = scratch.0.join("out");
    let compile = build(source, &out);
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let pack: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    let exe = out.join(pack["retention"]["image"]["file"].as_str().unwrap());
    let native = Command::new(exe).output().unwrap();
    assert!(
        native.status.success(),
        "{}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(native.stdout, vm.stdout);
    assert_eq!(native.stderr, vm.stderr);
}

#[test]
fn default_cranelift_pe_observes_the_same_scalar_sequence_equality_as_vm() {
    let scratch = Scratch::new();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/scalar-sequence-equality.test.wang");
    assert_default_pe(&scratch, &source, b"scalar sequence equality matched\n");
}

#[test]
fn default_cranelift_pe_observes_the_same_nested_sequence_equality_as_vm() {
    let scratch = Scratch::new();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/nested-sequence-equality.test.wang");
    assert_default_pe(&scratch, &source, b"nested sequence equality matched\n");
}

#[test]
fn native_matches_the_vm_cutoff_for_deep_values_and_inner_aliases() {
    let scratch = Scratch::new();
    let source = scratch.0.join("depth.wang");
    let mut program = String::from("fn main() {\n");
    for (name, value) in [
        ("a", "[1]"),
        ("b", "[1]"),
        ("c", "a1"),
        ("x", "[]"),
        ("y", "[]"),
    ] {
        writeln!(program, "    let {name}1: [int] = {value};").unwrap();
        for level in 2..=34 {
            let prev = level - 1;
            // Infer the nested type a layer at a time without hitting parser nesting limits.
            writeln!(program, "    let {name}{level} = [{name}{prev}];").unwrap();
        }
    }
    for comparison in [
        "a32 == b32",
        "a33 != b33",
        "a33 == c33",
        "a34 != c34",
        "x33 == y33",
    ] {
        writeln!(program, "    Assert({comparison});").unwrap();
    }
    program.push_str("    Io.Println(\"sequence depth matched\");\n}\n");
    std::fs::write(&source, program).unwrap();
    assert_default_pe(&scratch, &source, b"sequence depth matched\n");
}

#[test]
fn native_refuses_an_exact_sequence_with_an_unsupported_leaf() {
    let scratch = Scratch::new();
    let source = scratch.0.join("unsupported.wang");
    std::fs::write(
        &source,
        r#"class Cell {
    value: int;
}

fn main() {
    let one: [List<Cell>] = [[new Cell { value: 7 }]];
    let copy: [List<Cell>] = [[new Cell { value: 7 }]];
    Io.Println(one == copy);
}
"#,
    )
    .unwrap();
    let vm = run_vm(&source);
    assert!(
        vm.status.success(),
        "{}",
        String::from_utf8_lossy(&vm.stderr)
    );
    assert_eq!(vm.stdout, b"true\n");
    let out = scratch.0.join("out");
    let compile = build(&source, &out);
    let diagnostic = String::from_utf8_lossy(&compile.stderr);
    assert!(!compile.status.success(), "{diagnostic}");
    assert!(
        diagnostic.contains("checked sequence equality does not support element type")
            && diagnostic.contains("Cell"),
        "{diagnostic}"
    );
    assert!(!out.join("wang.pack.json").exists());
}
