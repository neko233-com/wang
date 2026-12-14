#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::{
    fs,
    io::ErrorKind,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const FIXTURE: &str = include_str!("../../../tests/checked-packed-local-record-arrays.test.wang");

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..32 {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("wang-packed-local-{}-{n}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create packed-local scratch: {e}"),
            }
        }
        panic!("no packed-local scratch available");
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(exe: impl AsRef<Path>, dir: &Path, args: &[&str], memory_stats: bool) -> Output {
    let mut child = Command::new(exe.as_ref());
    child
        .creation_flags(0x0800_0000)
        .current_dir(dir)
        .env_remove("WANG_AOT_CC")
        .env_remove("WANG_AOT_MEMSTATS")
        .args(args);
    if memory_stats {
        child.env("WANG_AOT_MEMSTATS", "1");
    }
    child.output().unwrap()
}

fn wang(dir: &Path, args: &[&str]) -> Output {
    run(env!("CARGO_BIN_EXE_wang"), dir, args, false)
}

fn default_pe(dir: &Path, file: &str, output: &str) -> PathBuf {
    let build = wang(dir, &["build", file, "--no-plugins", "-o", output]);
    assert!(build.status.success(), "{build:?}");
    let out = dir.join(output);
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    out.join(pack["retention"]["image"]["file"].as_str().unwrap())
}

#[test]
fn physical_source_archive_and_win64_pe_match_for_packed_rows() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    fs::write(dir.join("main.wang"), FIXTURE).unwrap();

    let layout = wang(dir, &["layout", "main.wang", "--type", "Point", "--json"]);
    assert!(layout.status.success(), "{layout:?}");
    let json: serde_json::Value = serde_json::from_slice(&layout.stdout).unwrap();
    let point = &json["types"][0];
    assert_eq!(point["size"], 12);
    assert_eq!(point["align"], 4);
    assert_eq!(point["fields"][0]["offset"], 0);
    assert_eq!(point["fields"][1]["offset"], 8);

    let vm = wang(dir, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"129\n");
    assert!(vm.stderr.is_empty(), "{vm:?}");

    let pack = wang(dir, &["build-lib", "main.wang", "-o", "packed.wanglib"]);
    assert!(pack.status.success(), "{pack:?}");
    let archive = wang(dir, &["run", "packed.wanglib"]);
    assert!(archive.status.success(), "{archive:?}");
    assert_eq!(archive.stdout, vm.stdout);

    let native = run(default_pe(dir, "main.wang", "native"), dir, &[], false);
    assert!(native.status.success(), "{native:?}");
    assert_eq!(native.stdout, vm.stdout);
    assert_eq!(native.stderr, vm.stderr);

    // Remove only output formatting. The actual row construction,
    // nested dynamic reads and assertions still run in this new PE.
    let control = FIXTURE.replace("    Io.Println(trace);\n", "");
    assert_ne!(control, FIXTURE);
    fs::write(dir.join("cost.wang"), control).unwrap();
    let stats = run(default_pe(dir, "cost.wang", "cost"), dir, &[], true);
    assert!(
        stats.status.success() && stats.stdout.is_empty(),
        "{stats:?}"
    );
    assert!(
        String::from_utf8_lossy(&stats.stderr).contains("wang-memstats alloc_n=0 alloc_bytes=0 "),
        "{stats:?}"
    );
}

#[test]
fn dynamic_bounds_fail_before_read_or_following_effect_in_both_backends() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    fs::write(
        dir.join("main.wang"),
        r#"
        import os;
        struct Point { x: int32; }
        fn read(index: int) -> int32 {
            let rows: [Point; 2] = [new Point { x: 1 }, new Point { x: 2 }];
            return rows[index].x;
        }
        fn main() {
            let args = os.args();
            Io.Println("before");
            Io.Println(read(ParseI64(args.Get(0))));
            Io.Println("after");
        }
    "#,
    )
    .unwrap();
    let exe = default_pe(dir, "main.wang", "native");
    for index in ["-1", "2"] {
        for output in [
            wang(dir, &["run", "main.wang", "--", index]),
            run(&exe, dir, &[index], false),
        ] {
            assert!(!output.status.success(), "{output:?}");
            assert_eq!(output.stdout, b"before\n", "{output:?}");
            assert!(
                String::from_utf8_lossy(&output.stderr)
                    .contains("packed record array index out of bounds"),
                "{output:?}"
            );
        }
    }
}
