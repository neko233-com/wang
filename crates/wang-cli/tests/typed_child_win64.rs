//! Opt-in contract for the isolated checked-async compiler, not the default
//! language gate. Build the runtime object before compiling this test binary.
#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

#[path = "support/fixture_process.rs"]
mod fixture_process;
#[allow(dead_code)]
mod support;

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new(source: &str) -> Self {
        assert!(
            wang_core::ir::TYPED_ASYNC_ENABLED,
            "requires the isolated checked-async compiler"
        );
        let dir = Self(support::exclusive_temp_dir("typed-child-win64"));
        fs::write(dir.0.join("entry.wang"), source).unwrap();
        dir
    }

    fn run(&self, exe: impl AsRef<Path>, args: &[&str], hosted: bool) -> Output {
        let mut command = Command::new(exe.as_ref());
        command
            .current_dir(&self.0)
            .args(args)
            .env_remove("WANG_AOT_MEMSTATS")
            .env_remove("WANG_AOT_CC")
            .env("TMP", &self.0)
            .env("TEMP", &self.0);
        if hosted {
            command.env("WANG_AOT_CC", "1");
        }
        fixture_process::run(&mut command)
    }

    fn build(&self, hosted: bool) -> Output {
        self.run(
            env!("CARGO_BIN_EXE_wang"),
            &["build", "entry.wang", "--no-plugins", "-o", "native"],
            hosted,
        )
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const SIGNED: &str = r#"
async fn score(n: int32) -> int32 { return n; }
async fn consume(n: int32) {
    let child = score(n);
    let outcome = await child;
    let result: int32 = match (outcome) {
        TaskOutcome.Ready(value) => value,
        TaskOutcome.Cancelled() => -1,
        TaskOutcome.Failed() => -2
    };
    Io.Println(result);
}
fn main() {
    let min: int32 = -2147483647 - 1;
    let first = consume(min);
    Assert(first.Join() && first.IsCompleted());
    let second = consume(-1);
    Assert(second.Join());
    let third = consume(0);
    Assert(third.Join());
    let last = consume(2147483647);
    Assert(last.Join() && last.IsCompleted());
}
"#;

const FAILED: &str = r#"
async fn score(n: int32) -> int32 { return n / n; }
async fn consume(n: int32, out: Channel<int32>) {
    let child = score(n);
    let outcome = await child;
    let result: int32 = match (outcome) {
        TaskOutcome.Ready(value) => value,
        TaskOutcome.Cancelled() => -1,
        TaskOutcome.Failed() => -2
    };
    out.TrySend(result);
}
fn main() {
    let out: Channel<int32> = Channel.Create(2);
    let job = consume(0, out);
    Assert(!job.Join() && job.IsFailed() && !job.IsCancelled());
    AssertEq(out.Len(), 1);
    Io.Println(out.Receive());
    let next = consume(7, out);
    Assert(next.Join() && next.IsCompleted());
    AssertEq(out.Len(), 1);
    Io.Println(out.Receive());
}
"#;

fn parity(source: &str, expected: &[u8], diagnostics: &[u8]) {
    let dir = Scratch::new(source);
    let vm = dir.run(env!("CARGO_BIN_EXE_wang"), &["run", "entry.wang"], false);
    assert_eq!(vm.status.code(), Some(0), "{vm:?}");
    assert_eq!(vm.stdout, expected, "{vm:?}");
    assert_eq!(vm.stderr, diagnostics, "{vm:?}");
    let built = dir.build(false);
    assert!(built.status.success(), "{built:?}");
    let out = dir.0.join("native");
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    let image = out.join(pack["retention"]["image"]["file"].as_str().unwrap());
    let native = dir.run(image, &[], false);
    assert_eq!(native.status.code(), Some(0), "{native:?}");
    assert_eq!(native.stdout, expected, "{native:?}");
    assert_eq!(native.stderr, diagnostics, "{native:?}");
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the CLI"]
fn signed_child_preserves_extremes_and_order() {
    parity(SIGNED, b"-2147483648\n-1\n0\n2147483647\n", b"");
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the CLI"]
fn failed_child_delivers_once_and_keeps_parent_failure() {
    parity(FAILED, b"-2\n1\n", b"wang: task panic: division by zero\n");
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the CLI"]
fn captured_unit_distinguishes_ready_cancelled_and_failed() {
    parity(
        include_str!("support/typed_unit_outcomes.wang.txt"),
        b"1\n2\n3\n",
        b"wang: task panic: unit-target-failure\n",
    );
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the CLI"]
fn hosted_override_rejects_before_writing_an_image() {
    let dir = Scratch::new(SIGNED);
    let result = dir.build(true);
    assert!(!result.status.success(), "{result:?}");
    assert!(
        String::from_utf8_lossy(&result.stderr)
            .contains("typed child requires the default self-linked Windows x64 MSVC backend"),
        "{result:?}"
    );
    for file in ["entry.exe", "entry.obj", "wang.pack.json"] {
        assert!(!dir.0.join("native").join(file).exists(), "{file}");
    }
}
