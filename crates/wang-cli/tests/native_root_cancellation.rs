#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::{fs, path::{Path, PathBuf}, process::{Command, Output}};

#[path = "support/fixture_process.rs"]
mod fixture_process;
#[allow(dead_code)]
mod support;

const CANCELLED: &str = include_str!("../../../tests/fixtures/win64-root-cancel-checked.wang");
const LIVE: &str = include_str!("../../../tests/fixtures/win64-root-cancel-live.wang");

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        // Remove only the exclusive fixture root reserved by this test.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(program: impl AsRef<Path>, cwd: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(program.as_ref());
    command.current_dir(cwd)
        .env_remove("WANG_SANDBOX")
        .env_remove("WANG_AOT_CC")
        .env_remove("WANG_AOT_TIMING")
        .env_remove("WANG_AOT_MEMSTATS")
        .args(args);
    fixture_process::run(&mut command)
}

fn source_and_standalone(label: &str, source: &str) -> (Output, Output) {
    let scratch = Scratch(support::exclusive_temp_dir(label));
    let source_dir = scratch.0.join("source");
    let image_dir = scratch.0.join("image");
    let cold_cwd = scratch.0.join("empty-cwd");
    for path in [&source_dir, &image_dir, &cold_cwd] {
        fs::create_dir(path).unwrap();
    }
    let entry = source_dir.join("entry.wang");
    fs::write(&entry, source).unwrap();
    let cli = env!("CARGO_BIN_EXE_wang");
    let vm = run(cli, &source_dir, &["run", "entry.wang"]);
    let build = run(cli, &source_dir, &["build", "entry.wang", "--no-plugins", "-o", "native"]);
    assert_eq!(build.status.code(), Some(0), "{build:?}");
    let out = source_dir.join("native");
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    let file = pack["retention"]["image"]["file"].as_str().unwrap();
    let name = Path::new(file);
    assert_eq!(name.file_name().and_then(|s| s.to_str()), Some(file), "{file}");
    assert_eq!(name.extension().and_then(|s| s.to_str()), Some("exe"), "{file}");
    let image = image_dir.join(name);
    let pe = fs::read(out.join(name)).unwrap();
    assert!(pe.len() >= 64 && pe.starts_with(b"MZ"), "{file}");
    let header = u32::from_le_bytes(pe[0x3c..0x40].try_into().unwrap()) as usize;
    assert_eq!(pe.get(header..header + 6), Some(&b"PE\0\0\x64\x86"[..]), "{file}");
    fs::copy(out.join(name), &image).unwrap();
    assert!(fs::read(&image).unwrap() == pe, "{file}");
    fs::remove_file(entry).unwrap();
    assert_eq!(fs::read_dir(&image_dir).unwrap().count(), 1);
    assert_eq!(fs::read_dir(&cold_cwd).unwrap().count(), 0);
    let native = run(&image, &cold_cwd, &[]);
    (vm, native)
}

#[test]
fn cancelled_root_token_throws_before_continuation_in_vm_and_standalone_win64() {
    let (vm, native) = source_and_standalone("cancelled-root-token", CANCELLED);
    for output in [&vm, &native] {
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert_eq!(output.stdout, b"checked-live-token\n", "{output:?}");
    }
    let vm_error = std::str::from_utf8(&vm.stderr).unwrap();
    assert_eq!(vm_error.matches("cancellation token was cancelled").count(), 1, "{vm_error}");
    assert_eq!(native.stderr, b"wang: cancellation token was cancelled\n", "{native:?}");
}

#[test]
fn live_root_token_throws_nothing_in_vm_and_standalone_win64() {
    let (vm, native) = source_and_standalone("live-root-token", LIVE);
    for output in [&vm, &native] {
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(output.stdout, b"checked-live-token\ncontinued\n", "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
    }
}
