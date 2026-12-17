#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

#[path = "support/fixture_process.rs"]
mod fixture_process;

use std::{
    fs,
    io::ErrorKind,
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
                std::env::temp_dir().join(format!("wang-f32-memory-{}-{id}", std::process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create float memory scratch directory: {e}"),
            }
        }
        panic!("no exclusive float memory test directory available");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(path: impl AsRef<Path>, dir: &Path, args: &[&str]) -> Output {
    fixture_process::run(
        Command::new(path.as_ref())
            .current_dir(dir)
            .env("TMP", dir)
            .env("TEMP", dir)
            .env_remove("WANG_AOT_CC")
            .args(args),
    )
}

fn wang(dir: &Path, args: &[&str]) -> Output {
    run(env!("CARGO_BIN_EXE_wang"), dir, args)
}

fn native(dir: &Path, source: &str) -> PathBuf {
    let build = wang(dir, &["build", source, "--no-plugins", "-o", "native"]);
    assert!(build.status.success(), "{build:?}");
    let out = dir.join("native");
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    out.join(pack["retention"]["image"]["file"].as_str().unwrap())
}

#[test]
fn packed_float_lane_words_match_from_vm_to_fresh_win64_pe() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    fs::write(
        dir.join("main.wang"),
        include_str!("../../../tests/checked-float32x4-byte-access.test.wang"),
    )
    .unwrap();
    let vm = wang(dir, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert!(vm.stderr.is_empty(), "{vm:?}");
    assert_eq!(vm.stdout, b"float32x4 byte windows passed\n");

    let image = native(dir, "main.wang");
    let pe = run(image, dir, &[]);
    assert!(pe.status.success(), "{pe:?}");
    assert_eq!(pe.stdout, vm.stdout);
    assert_eq!(pe.stderr, vm.stderr);
}

#[test]
fn bad_native_float_window_stops_the_case_and_preserves_the_next_case() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    let fixture = r#"
@Test
fn bad_store() {
    let data = Bytes.New(17);
    for i in 0..17 {
        data[i] = 90;
    }
    Simd.StoreFloat32(data, 2, Simd.Float32x4(0.0, 1.0, 2.0, 3.0));
    var unchanged = true;
    for i in 0..17 {
        if (data[i] != 90) {
            unchanged = false;
        }
    }
    if (unchanged) {
        Io.Println("invalid SIMD store left every byte intact");
    } else {
        Io.Println("partial write detected");
    }
}
@Test
fn next_case() {
    Io.Println("SIMD case recovered");
}
fn main() {
    bad_store();
}
"#;
    fs::write(dir.join("bounds.test.wang"), fixture).unwrap();
    let image = native(dir, "bounds.test.wang");
    let pe = run(image, dir, &[]);
    assert!(!pe.status.success(), "{pe:?}");
    let normal_log = format!(
        "{}{}",
        String::from_utf8_lossy(&pe.stdout),
        String::from_utf8_lossy(&pe.stderr)
    );
    assert!(
        normal_log.contains("Simd.StoreFloat32: byte range out of bounds"),
        "{normal_log}"
    );
    assert!(
        !normal_log.contains("left every byte intact"),
        "{normal_log}"
    );

    // A rejected access must no longer execute the old post-failure probe.
    // The AOT IR test checks the independent no-store property of that edge.
    let harness = wang(
        dir,
        &[
            "test",
            "bounds.test.wang",
            "--native",
            "--strict",
            "--verbose",
            "-j",
            "1",
        ],
    );
    assert!(!harness.status.success(), "{harness:?}");
    let case_log = format!(
        "{}{}",
        String::from_utf8_lossy(&harness.stdout),
        String::from_utf8_lossy(&harness.stderr)
    );
    assert!(
        case_log.contains("Simd.StoreFloat32: byte range out of bounds"),
        "{case_log}"
    );
    assert!(
        !case_log.contains("invalid SIMD store left every byte intact"),
        "{case_log}"
    );
    assert!(!case_log.contains("partial write detected"), "{case_log}");
    assert!(case_log.contains("test bad_store ... FAILED"), "{case_log}");
    assert!(case_log.contains("SIMD case recovered"), "{case_log}");
    assert!(case_log.contains("test next_case ... ok"), "{case_log}");
}
