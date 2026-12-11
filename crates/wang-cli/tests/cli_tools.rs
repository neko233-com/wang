use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before epoch")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("wang-cli-{name}-{}-{nanos}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("clean scratch dir");
    }
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn wang() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wang"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("repo root")
}

#[test]
fn run_coroutine_example_joins_both_workers() {
    let source = repo_root().join("examples").join("coroutine.wang");
    let out = wang()
        .arg("run")
        .arg(&source)
        .output()
        .expect("run coroutine example");
    assert!(
        out.status.success(),
        "coroutine failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    for expected in [
        "main start",
        "worker 1 tick 0",
        "worker 1 tick 1",
        "worker 1 tick 2",
        "worker 1 done",
        "worker 2 tick 0",
        "worker 2 tick 1",
        "worker 2 tick 2",
        "worker 2 done",
        "main end",
    ] {
        assert!(stdout.contains(expected), "missing {expected:?}: {stdout}");
    }
}

#[test]
fn run_linq_example_filters_and_maps() {
    let source = repo_root().join("examples").join("linq.wang");
    let out = wang()
        .arg("run")
        .arg(&source)
        .output()
        .expect("run linq example");
    assert!(
        out.status.success(),
        "linq failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        stdout.replace("\r\n", "\n").trim(),
        "[2, 4]\n[4, 16]\ntrue\nfalse\n2\n2\nWANG!"
    );
}

#[test]
fn run_mn_example_completes_more_goroutines_than_workers() {
    let source = repo_root().join("examples").join("mn.wang");
    let out = wang()
        .arg("run")
        .arg(&source)
        .output()
        .expect("run M:N example");
    assert!(
        out.status.success(),
        "M:N failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let workers = stdout
        .lines()
        .filter(|line| line.starts_with("worker "))
        .count();
    assert_eq!(workers, 32, "{stdout}");
    assert!(stdout.contains("main end"), "{stdout}");
}

#[test]
fn run_thread_example_reports_distinct_workers() {
    let source = repo_root().join("examples").join("thread.wang");
    let out = wang()
        .arg("run")
        .arg(&source)
        .output()
        .expect("run thread example");
    assert!(
        out.status.success(),
        "thread failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("main thread="), "{stdout}");
    assert!(stdout.contains("parallelism="), "{stdout}");
    assert!(stdout.contains("worker 1 thread="), "{stdout}");
    assert!(stdout.contains("worker 2 thread="), "{stdout}");
}

#[test]
fn pprof_prints_json_report() {
    let hello = repo_root().join("examples").join("hello.wang");
    let out = wang()
        .arg("pprof")
        .arg(&hello)
        .arg("--json")
        .output()
        .expect("run wang pprof");
    assert!(
        out.status.success(),
        "pprof failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"format\": \"wang-pprof/1\""), "{stdout}");
    assert!(stdout.contains("\"name\": \"m0::main\""), "{stdout}");
    assert!(stdout.contains("hello wang"), "{stdout}");
}

#[test]
fn build_lib_mode_writes_archive_and_manifest() {
    let dir = scratch("pack-lib");
    let archive = dir.join("hotpatch.wanglib");
    let hotpatch = repo_root().join("examples").join("hotpatch");
    let out = wang()
        .arg("build")
        .arg(&hotpatch)
        .arg("--mode")
        .arg("lib")
        .arg("-o")
        .arg(&archive)
        .output()
        .expect("run wang build --mode lib");
    assert!(
        out.status.success(),
        "build --mode lib failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(archive.is_file(), "archive missing");
    let manifest =
        std::fs::read_to_string(archive.with_extension("pack.json")).expect("pack manifest");
    assert!(manifest.contains("\"mode\": \"lib\""), "{manifest}");
    assert!(manifest.contains("\"target\": \"wanglib-server\""), "{manifest}");

    let run = wang()
        .arg("run")
        .arg(&archive)
        .output()
        .expect("run archive");
    assert!(run.status.success(), "archive does not run: {:?}", run);
    assert!(
        String::from_utf8_lossy(&run.stdout).contains("server room-42"),
        "{:?}",
        String::from_utf8_lossy(&run.stdout)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn analysis_json_report_is_single_document() {
    let hello = repo_root().join("examples").join("hello.wang");
    let out = wang()
        .arg("analysis")
        .arg(&hello)
        .arg("--json")
        .arg("--top")
        .arg("3")
        .output()
        .expect("run wang analysis");
    assert!(
        out.status.success(),
        "analysis failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let doc: serde_json::Value = serde_json::from_str(&stdout).expect("pure JSON report");
    assert_eq!(doc["format"], "wang-analysis/1");
    assert_eq!(doc["status"], "exited");
    assert!(doc["stdout"].as_str().unwrap_or("").contains("hello wang"));
    assert!(doc["profile"]
        .as_array()
        .unwrap_or(&Vec::new())
        .iter()
        .any(|row| row["name"] == "m0::main"));
}

#[test]
fn build_rejects_unknown_mode() {
    let hello = repo_root().join("examples").join("hello.wang");
    let out = wang()
        .arg("build")
        .arg(&hello)
        .arg("--mode")
        .arg("nonsense")
        .output()
        .expect("run wang build");
    assert!(!out.status.success(), "unknown mode must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("unknown build mode"), "{stderr}");
}

#[test]
fn build_bin_rejects_lib_mode() {
    let hello = repo_root().join("examples").join("hello.wang");
    let out = wang()
        .arg("build-bin")
        .arg(&hello)
        .arg("--mode")
        .arg("lib")
        .output()
        .expect("run wang build-bin");
    assert!(!out.status.success(), "build-bin --mode lib must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("build-lib"), "{stderr}");
}

#[test]
fn build_cpp_rejects_lib_mode() {
    let hello = repo_root().join("examples").join("hello.wang");
    let out = wang()
        .arg("build-cpp")
        .arg(&hello)
        .arg("--mode")
        .arg("LIB")
        .output()
        .expect("run wang build-cpp");
    assert!(!out.status.success(), "build-cpp --mode lib must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("build-lib"), "{stderr}");
}

#[test]
fn build_bin_outputs_a_standalone_executable() {
    let dir = scratch("build-bin");
    let hello = repo_root().join("examples").join("hello.wang");
    let out_dir = dir.join("out");
    let build = wang()
        .arg("build-bin")
        .arg(&hello)
        .arg("-o")
        .arg(&out_dir)
        .output()
        .expect("run wang build-bin");
    assert!(
        build.status.success(),
        "build-bin failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let exe = out_dir.join(format!("hello{}", std::env::consts::EXE_SUFFIX));
    assert!(exe.is_file(), "missing {}", exe.display());
    let run = Command::new(&exe)
        .current_dir(&dir)
        .output()
        .expect("run build-bin output");
    assert!(run.status.success(), "{:?}", run);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "hello wang, total = 10");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_rejects_invalid_source_without_rewriting() {
    let dir = scratch("format-invalid");
    let file = dir.join("broken.wang");
    let original = "fn main() {\nlet a = ;\n}\n";
    std::fs::write(&file, original).expect("write probe");
    let out = wang()
        .arg("format")
        .arg(&file)
        .output()
        .expect("run wang format");
    assert!(!out.status.success(), "invalid source must fail");
    assert_eq!(
        std::fs::read_to_string(&file).expect("read probe"),
        original,
        "formatter must not rewrite unparsable source"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_preserves_raw_string_contents() {
    let dir = scratch("format-raw");
    let file = dir.join("raw.wang");
    let original = "fn main() {\n    let s = r#\"line1\n  line2\n      line3\"#;\n    Io.Println(s);\n}\n";
    std::fs::write(&file, original).expect("write probe");
    let out = wang()
        .arg("format")
        .arg(&file)
        .output()
        .expect("run wang format");
    assert!(
        out.status.success(),
        "format failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&file).expect("read probe"),
        original,
        "raw string indentation must be byte-for-byte preserved"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_bin_aot_compiles_recursion_and_control_flow() {
    let dir = scratch("build-bin-aot-flow");
    let source = dir.join("main.wang");
    std::fs::write(
        &source,
        r#"fn fib(n: int) -> int {
    if (n < 2) {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

fn main() {
    var total = 0;
    for i in 0..5 {
        total += i;
    }
    Io.Println("fib={fib(10)} total={total}");
}
"#,
    )
    .expect("write AOT source");
    let out_dir = dir.join("out");
    let build = wang()
        .arg("build-bin")
        .arg(&source)
        .arg("-o")
        .arg(&out_dir)
        .arg("--no-plugins")
        .output()
        .expect("run wang build-bin");
    assert!(
        build.status.success(),
        "AOT build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let exe = out_dir.join(format!("main{}", std::env::consts::EXE_SUFFIX));
    let run = Command::new(&exe).output().expect("run AOT binary");
    assert!(run.status.success(), "{:?}", run);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "fib=55 total=10");
    assert!(!out_dir.join("wang_host.dll").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_bin_appends_the_plugin_host_without_a_sidecar() {
    let dir = scratch("build-bin-embedded-host");
    let source = dir.join("main.wang");
    std::fs::write(&source, "fn main() {\n    Io.Println(\"embedded\");\n}\n")
        .expect("write AOT source");
    let host = dir.join("fake_wang_host.bin");
    std::fs::write(&host, vec![0x5au8; 4096]).expect("write fake host");
    let out_dir = dir.join("out");
    let build = wang()
        .arg("build-bin")
        .arg(&source)
        .arg("-o")
        .arg(&out_dir)
        .env("WANG_HOST_RUNTIME", &host)
        .output()
        .expect("run wang build-bin");
    assert!(
        build.status.success(),
        "AOT build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    assert!(!out_dir.join("wang_host.dll").exists());
    assert!(!out_dir.join("libwang_host.so").exists());
    assert!(!out_dir.join("libwang_host.dylib").exists());
    let exe = out_dir.join(format!("main{}", std::env::consts::EXE_SUFFIX));
    let run = Command::new(&exe).output().expect("run AOT binary");
    assert!(run.status.success(), "{:?}", run);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "embedded");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_bin_unsupported_feature_fails_loudly_in_native_and_auto() {
    // Probe selection: the native AOT backend has no reflection runtime, so
    // `reflect.new` (which needs reflected type metadata to construct an
    // object at runtime) has no Cranelift lowering. It is a stable
    // unsupported feature: it must fail loudly under `--backend native` and
    // `--backend auto` instead of being silently hidden behind a VM bundle.
    // (Earlier probes `class` instances and `math.pow` are now lowered and
    // were swapped out once implemented; do not leave a feature unimplemented
    // just to keep this probe green.)
    let dir = scratch("build-bin-aot-unsupported");
    let source = dir.join("main.wang");
    std::fs::write(
        &source,
        "fn main() {\n    let p = Reflect.New(\"ReflectProbe\");\n    Io.Println(p);\n}\n",
    )
    .expect("write unsupported source");
    for backend in ["native", "auto"] {
        let out_dir = dir.join(format!("out-{backend}"));
        let build = wang()
            .arg("build-bin")
            .arg(&source)
            .arg("-o")
            .arg(&out_dir)
            .arg("--backend")
            .arg(backend)
            .output()
            .expect("run wang build-bin");
        assert!(
            !build.status.success(),
            "unsupported feature must fail loudly under {backend}"
        );
        let stderr = String::from_utf8_lossy(&build.stderr);
        assert!(stderr.contains("native AOT backend failed"), "{stderr}");
        assert!(stderr.contains("does not support"), "{stderr}");
    }
    // The explicit vm backend still bundles the interpreter directly.
    let vm_source = dir.join("vm.wang");
    std::fs::write(
        &vm_source,
        "class Player {\n    hp: int;\n}\n\nfn main() {\n    let p = new Player { hp: 1 };\n    Io.Println(p.hp);\n}\n",
    )
    .expect("write vm source");
    let vm_dir = dir.join("out-vm");
    let vm = wang()
        .arg("build-bin")
        .arg(&vm_source)
        .arg("-o")
        .arg(&vm_dir)
        .arg("--backend")
        .arg("vm")
        .output()
        .expect("run wang build-bin --backend vm");
    assert!(
        vm.status.success(),
        "vm bundle failed: {}",
        String::from_utf8_lossy(&vm.stderr)
    );
    let exe = vm_dir.join(format!(
        "{}{}",
        vm_source.file_stem().unwrap().to_string_lossy(),
        std::env::consts::EXE_SUFFIX
    ));
    let run = Command::new(&exe).output().expect("run vm bundle");
    assert!(run.status.success(), "{:?}", run);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "1");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_bin_vm_flag_keeps_the_embedded_bundle() {
    let dir = scratch("build-bin-vm");
    let hello = repo_root().join("examples").join("hello.wang");
    let out_dir = dir.join("out");
    let build = wang()
        .arg("build-bin")
        .arg(&hello)
        .arg("-o")
        .arg(&out_dir)
        .arg("--vm")
        .output()
        .expect("run wang build-bin --vm");
    assert!(
        build.status.success(),
        "VM bundle failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let exe = out_dir.join(format!("hello{}", std::env::consts::EXE_SUFFIX));
    let run = Command::new(&exe).output().expect("run VM bundle");
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "hello wang, total = 10");
    let _ = std::fs::remove_dir_all(&dir);
}
#[test]
fn ownership_check_flags_use_after_move() {
    let dir = scratch("ownership");
    let bad = dir.join("bad.wang");
    std::fs::write(
        &bad,
        "class Ctx {\n    n: int;\n}\n\nfn touch(c: Ctx) -> int {\n    return 1;\n}\n\nfn main() {\n    var a = new Ctx { n: 0 };\n    var b = a;\n    Io.Println(\"{touch(a)}\");\n}\n",
    )
    .expect("write bad.wang");
    let out = wang()
        .arg("check")
        .arg(&bad)
        .arg("--ownership")
        .output()
        .expect("run wang check --ownership");
    assert!(!out.status.success(), "expected owned-mode violation to fail");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("E_MOVE_USE"), "missing E_MOVE_USE: {text}");

    let good = dir.join("good.wang");
    std::fs::write(
        &good,
        "class Ctx {\n    n: int;\n}\n\nfn touch(c: Ctx) -> int {\n    return 1;\n}\n\nfn main() {\n    var a = new Ctx { n: 0 };\n    var b = a;\n    Io.Println(\"{touch(b)}\");\n}\n",
    )
    .expect("write good.wang");
    let ok = wang()
        .arg("check")
        .arg(&good)
        .arg("--ownership")
        .output()
        .expect("run wang check --ownership");
    assert!(
        ok.status.success(),
        "clean program rejected: {}{}",
        String::from_utf8_lossy(&ok.stdout),
        String::from_utf8_lossy(&ok.stderr)
    );
    assert!(String::from_utf8_lossy(&ok.stdout).contains("ownership: ok"));
    let _ = std::fs::remove_dir_all(&dir);
}
