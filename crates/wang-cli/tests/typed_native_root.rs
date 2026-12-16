#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

#[path = "support/fixture_process.rs"]
mod fixture_process;
#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("typed-native-root"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // Only the directory this fixture created exclusively.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(image: impl AsRef<Path>, dir: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(image.as_ref());
    command
        .current_dir(dir)
        .env_remove("WANG_SANDBOX")
        .env_remove("WANG_JOIN_STATS")
        .env_remove("WANG_AOT_TIMING")
        .env_remove("WANG_AOT_CC")
        .args(args);
    fixture_process::run(&mut command)
}

fn execute_native(worker_first_statement: &str, expr: &str, capture: i32) -> Output {
    execute_source(&format!(r#"
async fn echo(n: int32) -> int32 {{ {worker_first_statement} return {expr}; }}
fn main() {{
    let pending: Task<int32> = Task.Launch(echo, {capture});
    let result: int32 = await pending;
    Io.Println(result);
}}
"#))
}

fn execute_source(text: &str) -> Output {
    let scratch = Scratch::new();
    let source_dir = scratch.0.join("source");
    let executable_dir = scratch.0.join("image");
    let cold_cwd = scratch.0.join("empty-working-directory");
    for dir in [&source_dir, &executable_dir, &cold_cwd] {
        fs::create_dir(dir).unwrap();
    }
    let source = source_dir.join("entry.wang");
    fs::write(&source, text).unwrap();

    let build = run(
        env!("CARGO_BIN_EXE_wang"),
        &source_dir,
        &["build", "entry.wang", "--no-plugins", "-o", "native"],
    );
    assert_eq!(build.status.code(), Some(0), "{build:?}");
    let out = source_dir.join("native");
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    let file = pack["retention"]["image"]["file"].as_str().unwrap();
    let name = Path::new(file);
    assert_eq!(name.file_name().and_then(|x| x.to_str()), Some(file), "{pack}");
    assert_eq!(name.extension().and_then(|x| x.to_str()), Some("exe"), "{pack}");
    let pe = out.join(file);
    let bytes = fs::read(&pe).unwrap();
    assert!(bytes.len() >= 0x40 && bytes.starts_with(b"MZ"), "{file}");
    let header = u32::from_le_bytes(bytes[0x3c..0x40].try_into().unwrap()) as usize;
    assert_eq!(bytes.get(header..header + 6), Some(&b"PE\0\0\x64\x86"[..]), "{file}");

    // Only the measured PE travels into the launch environment; do not
    // start from the producer directory or leave the source available there.
    let image = executable_dir.join(file);
    assert_eq!(fs::copy(&pe, &image).unwrap(), bytes.len() as u64);
    assert!(fs::read(&image).unwrap() == bytes, "{file}");
    fs::remove_file(source).unwrap();
    assert_eq!(fs::read_dir(&executable_dir).unwrap().count(), 1);
    assert_eq!(fs::read_dir(&cold_cwd).unwrap().count(), 0);
    let result = run(&image, &cold_cwd, &[]);
    let mut files: Vec<_> = fs::read_dir(&cold_cwd)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort_unstable();
    assert_eq!(files, ["fixture.stderr", "fixture.stdout"]);
    result
}

#[test]
fn exact_int32_typed_root_links_and_runs_as_standalone_win64_pe() {
    let output = execute_native("", "n", i32::MIN);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, b"-2147483648\n", "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn typed_native_worker_arithmetic_canonicalizes_signed_int32() {
    for (expr, capture, expected) in [
        ("n + 1", i32::MAX, i32::MIN),
        ("-n", i32::MIN, i32::MIN),
        ("((n + 1) * 3) - 4", i32::MAX, 2147483644),
        ("2147483647 + 1", 7, i32::MIN),
    ] {
        let output = execute_native("", expr, capture);
        assert_eq!(output.status.code(), Some(0), "{expr}: {output:?}");
        assert_eq!(output.stdout, format!("{expected}\n").as_bytes(), "{expr}: {output:?}");
        assert!(output.stderr.is_empty(), "{expr}: {output:?}");
    }
}

const LOCAL_RETURN_SOURCE: &str = r#"
async fn echo(n: int32) -> int32 { return n + 5; }
fn main() -> int32 {
    let input: int32 = -2147483648;
    let pending: Task<int32> = Task.Launch(echo, input);
    let result: int32 = await pending;
    return result;
}
"#;

#[test]
fn typed_native_returns_observed_int32_with_one_immutable_capture() {
    let cold = execute_source(LOCAL_RETURN_SOURCE);
    assert_eq!(cold.status.code(), Some(i32::MIN + 5), "{cold:?}");
    assert!(cold.stdout.is_empty() && cold.stderr.is_empty(), "{cold:?}");
}

#[test]
fn typed_native_rejects_wider_root_capture_and_return_shapes() {
    for source in [
        LOCAL_RETURN_SOURCE.replace("let input", "var input"),
        LOCAL_RETURN_SOURCE.replace("echo, input", "echo, input + 1"),
        LOCAL_RETURN_SOURCE.replace("return result;", "return input;"),
        LOCAL_RETURN_SOURCE.replace("return result;", "return result + 1;"),
        LOCAL_RETURN_SOURCE.replace("let result:", "Io.Println(7); let result:"),
    ] {
        let scratch = Scratch::new();
        fs::write(scratch.0.join("entry.wang"), &source).unwrap();
        let output = run(env!("CARGO_BIN_EXE_wang"), &scratch.0,
            &["build", "entry.wang", "--no-plugins", "-o", "refused"]);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert!(diagnostic.contains("E_TYPED_TASK_CONTEXT"), "{source}: {diagnostic}");
        assert!(!scratch.0.join("refused").exists(), "{source}");
    }
}

#[test]
fn typed_native_signed_assertion_publishes_only_the_successful_result() {
    let pass = execute_native("Assert(n >= 0);", "n + 1", i32::MAX);
    assert_eq!(pass.status.code(), Some(0), "{pass:?}");
    assert_eq!(pass.stdout, b"-2147483648\n", "{pass:?}");
    assert!(pass.stderr.is_empty(), "{pass:?}");

    let fail = execute_native("Assert(n >= 0);", "n + 1", i32::MIN);
    assert_eq!(fail.status.code(), Some(1), "{fail:?}");
    assert!(fail.stdout.is_empty(), "{fail:?}");
    let stderr = std::str::from_utf8(&fail.stderr).unwrap();
    assert_eq!(stderr.lines().filter(|line| *line == "E_TYPED_TASK_FAILED").count(), 1, "{stderr:?}");
}

#[test]
fn exact_int32_typed_native_worker_failure_stops_before_continuation() {
    let output = execute_native("Assert(false);", "n", i32::MIN);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let stderr = std::str::from_utf8(&output.stderr).unwrap();
    assert_eq!(stderr.lines().filter(|line| *line == "E_TYPED_TASK_FAILED").count(), 1, "{stderr:?}");
}
