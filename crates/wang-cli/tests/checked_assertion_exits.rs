use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..32 {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("wang-assert-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("create assertion test directory: {err}"),
            }
        }
        panic!("no exclusive assertion test directory available");
    }

    fn program(&self, source: &str) {
        fs::write(self.0.join("main.wang"), source).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn bounded(command: &mut Command) -> Output {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(30);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= end {
            let _ = child.kill();
            panic!(
                "command {command:?} timed out: {:?}",
                child.wait_with_output().unwrap()
            );
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    child.wait_with_output().unwrap()
}

fn wang(dir: &Path, args: &[&str]) -> Output {
    bounded(
        Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(dir)
            .args(args),
    )
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
fn run_native(dir: &Path) -> Output {
    let compile = wang(dir, &["build", "main.wang", "--no-plugins", "-o", "out"]);
    assert!(compile.status.success(), "{compile:?}");
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("out/wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    let image = pack["retention"]["image"]["file"].as_str().unwrap();
    bounded(Command::new(dir.join("out").join(image)).current_dir(dir))
}

#[test]
fn opted_in_assertions_are_terminal_without_losing_the_parent_or_sibling() {
    let scratch = Scratch::new();
    scratch.program(include_str!(
        "../../../tests/checked-assertion-exits.test.wang"
    ));
    let expected = b"wang: task panic: assertion failed\n\
                     wang: task panic: assertion failed: values are not equal\n\
                     wang: task panic: assertion failed: values are equal\n\
                     wang: task panic: division by zero\n\
                     wang: task panic: assertion failed\n";
    let vm = wang(&scratch.0, &["run", "main.wang"]);
    assert_eq!(vm.status.code(), Some(0), "{vm:?}");
    assert_eq!(vm.stdout, b"parent and sibling survived\n");
    assert_eq!(vm.stderr, expected);

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    {
        let native = run_native(&scratch.0);
        assert_eq!(native.status.code(), Some(0), "{native:?}");
        assert_eq!(native.stdout, vm.stdout);
        assert_eq!(native.stderr, vm.stderr);
    }
}

#[test]
fn the_same_checked_helper_keeps_its_ordinary_assertion_error_in_main() {
    let scratch = Scratch::new();
    scratch.program(
        r#"
fn worker() { AssertEq(17, 18); }
fn force_proof() { let task = Task.LaunchFallible(worker); task.Join(); }
fn main() { worker(); Io.Println("must not run"); }
"#,
    );
    let vm = wang(&scratch.0, &["run", "main.wang"]);
    assert_eq!(vm.status.code(), Some(1), "{vm:?}");
    assert!(vm.stdout.is_empty());
    let error = String::from_utf8_lossy(&vm.stderr);
    assert!(
        error.contains("assertion failed: `17` != `18`") && !error.contains("task panic"),
        "{error}"
    );

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    {
        let native = run_native(&scratch.0);
        assert_eq!(native.status.code(), Some(1), "{native:?}");
        assert!(native.stdout.is_empty());
        assert_eq!(
            native.stderr,
            b"wang: assertion failed: values are not equal\n"
        );
    }
}

#[test]
fn a_legacy_detached_task_keeps_its_existing_backend_failure_behavior() {
    let scratch = Scratch::new();
    scratch.program(
        r#"
fn worker() { AssertNe(1, 1); }
fn force_proof() { let task = Task.LaunchFallible(worker); task.Join(); }
fn main() {
    let legacy = Task.Launch(worker);
    Io.Println(legacy.Join());
    Io.Println(legacy.IsFailed());
}
"#,
    );
    let vm = wang(&scratch.0, &["run", "main.wang"]);
    assert_eq!(vm.status.code(), Some(0), "{vm:?}");
    assert_eq!(vm.stdout, b"true\nfalse\n");
    assert_eq!(
        vm.stderr,
        b"[wang] coroutine `worker` failed: runtime error: assertion failed: `1` == `1`\n"
    );

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    {
        let native = run_native(&scratch.0);
        assert_eq!(native.status.code(), Some(1), "{native:?}");
        assert!(native.stdout.is_empty());
        assert_eq!(native.stderr, b"wang: assertion failed: values are equal\n");
    }
}

#[test]
fn resume_proof_still_refuses_assertions_in_the_worker_and_helpers() {
    let scratch = Scratch::new();
    for statements in ["Assert(false);", "helper();"] {
        scratch.program(&format!(r#"
fn target() {{}}
fn helper() {{ AssertNe(1, 1); }}
async fn worker(t: Task) {{ let done = await t.Join(); {statements} }}
fn main() {{ let t = Task.LaunchScoped(target); let job = Task.LaunchResumable(worker, t); job.Join(); }}
"#));
        for args in [
            &["run", "main.wang"][..],
            &["build", "main.wang", "-o", "out", "--no-plugins"][..],
        ] {
            let output = wang(&scratch.0, args);
            assert!(!output.status.success(), "{output:?}");
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(
                error.contains("E_TASK_RESUME_UNPROVEN") && error.contains("assertions"),
                "{error}"
            );
            assert!(!scratch.0.join("out/wang.pack.json").exists());
        }
    }
}

#[test]
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
fn native_test_harness_still_reports_an_ordinary_assertion_failure() {
    let scratch = Scratch::new();
    fs::write(
        scratch.0.join("ordinary.test.wang"),
        "@test fn fails() { Assert(false); }",
    )
    .unwrap();
    let result = wang(
        &scratch.0,
        &["test", "ordinary.test.wang", "--native", "--strict", "-q"],
    );
    assert!(!result.status.success(), "{result:?}");
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        output.contains("assertion failed") && output.contains("1 failed"),
        "{output}"
    );
    assert!(!output.contains("task panic"), "{output}");
}
