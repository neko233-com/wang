use std::{
    fs,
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
            let path = std::env::temp_dir().join(format!(
                "wang-resume-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => panic!("cannot create a case directory: {e}"),
            }
        }
        panic!("no exclusive case directory available");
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
    let deadline = Instant::now() + Duration::from_secs(30);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let output = child.wait_with_output().unwrap();
            panic!("command {command:?} timed out: {output:?}");
        }
        // Test deadline only. The Wang synchronization uses channel handshakes.
        std::thread::sleep(Duration::from_millis(5));
    }
    child.wait_with_output().unwrap()
}

fn wang(dir: &Path, args: &[&str]) -> Output {
    bounded(
        Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(dir)
            .args(args)
            .env_remove("WANG_AOT_CC"),
    )
}

fn verify_case(source: &str, stdout: &[u8], stderr: &[u8]) {
    let dir = Scratch::new();
    fs::write(dir.0.join("entry.wang"), source).unwrap();
    let vm = wang(&dir.0, &["run", "entry.wang"]);
    assert_eq!(vm.status.code(), Some(0), "{vm:?}");
    assert_eq!(vm.stdout, stdout);
    assert_eq!(vm.stderr, stderr);

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    {
        let build = wang(&dir.0, &["build", "entry.wang", "-o", "pe", "--no-plugins"]);
        assert!(build.status.success(), "{build:?}");
        let pack: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.0.join("pe/wang.pack.json")).unwrap()).unwrap();
        assert_eq!(pack["target"], "bin-aot");
        assert!(pack["retention"]["pe_runtime"].is_object());
        let native = bounded(Command::new(dir.0.join("pe/entry.exe")).current_dir(&dir.0));
        assert_eq!(native.status.code(), Some(0), "{native:?}");
        assert_eq!(native.stdout, stdout);
        assert_eq!(native.stderr, stderr);
    }
}

#[test]
fn dormant_task_receives_exact_terminal_result_and_releases_captures() {
    verify_case(
        include_str!("support/resumable_task_join.wang"),
        b"42\n5\n5\n3\n7\n13\nresumed-and-clean\n",
        b"wang: task panic: resumable-target-failure\nwang: task panic: division by zero\n",
    );
}

#[test]
fn racing_readiness_and_cancellation_have_at_most_one_delivery() {
    verify_case(
        include_str!("support/resumable_task_race.wang"),
        b"100 single deliveries\n",
        b"",
    );
}

#[test]
fn over_capacity_fails_without_losing_a_ticket_and_unjoined_tasks_drain() {
    verify_case(
        include_str!("support/resumable_task_limit_drain.wang"),
        b"main-return\n42\n",
        b"",
    );
}

#[test]
fn unproven_continuations_fail_in_ordinary_check() {
    let dir = Scratch::new();
    let cases = [
        ("fn worker(t: Task) {}", "t", "named non-generic async Wang worker"),
        ("async fn worker(t: Task) { let x = true; let y = await t.Join(); }", "t", "first binding"),
        ("class C { fn Join() -> bool { return true; } } async fn worker(t: Task) { let x = await new C {}.Join(); }", "t", "first binding"),
        ("async fn worker(t: Task) { let a = await t.Join(); let b = await t.Join(); }", "t", "await is outside"),
        ("async fn worker(t: Task) { let a = await t.Join(); } fn indirect(t: Task) -> Task { return t; }", "indirect(t)", "unsupported resumable capture"),
        ("async fn worker(t: Task, alias: Task) { let a = await t.Join(); }", "t, t", "only the awaited Task"),
        ("async fn worker(t: Task, items: [int]) { let a = await t.Join(); }", "t, [1]", "unsupported resumable capture"),
        ("async fn worker(t: Task) { let a = await t.Join(); extern_helper(); } extern fn extern_helper();", "t", "foreign"),
        ("var value: int = 7; fn helper() -> int { return value; } async fn worker(t: Task) { let a = await t.Join(); helper(); }", "t", "globals"),
        ("async fn worker(t: Task, c: Channel<int>) { let b = await t.Join(); c.Receive(); }", "t, c", "Receive"),
    ];
    for (worker, captures, fragment) in cases {
        fs::write(
            dir.0.join("entry.wang"),
            format!(
                r#"
            {worker}
            fn target() {{}}
            fn main() {{
                let t = Task.Launch(target);
                let c: Channel<int> = Channel.Create(1);
                Task.LaunchResumable(worker, {captures});
            }}
        "#
            ),
        )
        .unwrap();
        let rejected = wang(&dir.0, &["check", "entry.wang", "--json"]);
        assert_eq!(rejected.status.code(), Some(1), "{rejected:?}");
        let document: serde_json::Value = serde_json::from_slice(&rejected.stdout).unwrap();
        let diagnostics = document["diagnostics"].as_array().unwrap();
        assert!(
            diagnostics.iter().any(|d| {
                d["code"] == "E_TASK_RESUME_UNPROVEN"
                    && d["message"].as_str().is_some_and(|m| m.contains(fragment))
            }),
            "{fragment}: {document}"
        );
    }
}

#[test]
fn unsupported_runtime_targets_are_explicit_errors() {
    let dir = Scratch::new();
    fs::write(
        dir.0.join("entry.wang"),
        include_str!("support/resumable_task_join.wang"),
    )
    .unwrap();
    for (args, reason) in [
        (
            vec!["build", "entry.wang", "--target", "wasm", "-o", "web"],
            "single-threaded WebAssembly runtime",
        ),
        (
            vec![
                "build-bin",
                "entry.wang",
                "--target",
                "x86_64-unknown-linux-musl",
                "--no-plugins",
                "-o",
                "linux",
            ],
            "only supported on Windows x64 MSVC",
        ),
        (
            vec!["run", "entry.wang", "--watch"],
            "does not support hot reload",
        ),
    ] {
        let rejected = wang(&dir.0, &args);
        assert_eq!(rejected.status.code(), Some(1), "{rejected:?}");
        let stderr = String::from_utf8_lossy(&rejected.stderr);
        assert!(stderr.contains(reason), "{stderr}");
    }
    assert!(!dir.0.join("web/bundle.json").exists());
    assert!(!dir.0.join("linux/entry").exists());
}
