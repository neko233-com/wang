#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static CASE: AtomicUsize = AtomicUsize::new(0);

fn fresh() -> PathBuf {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    for _ in 0..32 {
        let dir = tmp.join(format!(
            "ws-out-{}-{}",
            std::process::id(),
            CASE.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&dir) {
            Ok(()) => return dir,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("fixture directory: {error}"),
        }
    }
    panic!("no fresh fixture directory");
}

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn project(dir: &Path, version: &str, label: &str) {
    write(&dir.join("wang.toml"), &format!(
        "[package]\nname = \"overlap\"\nversion = \"{version}\"\nentry = \"main.wang\"\n[build]\nbefore = \"start.wang\"\n"
    ));
    write(
        &dir.join("main.wang"),
        &format!("fn main() {{ Io.Println(\"{label}\"); }}\n"),
    );
    write(
        &dir.join("start.wang"),
        &format!("fn main() {{ Io.Println(\"start {label}\"); }}\n"),
    );
}

fn cli(cwd: &Path, tmp: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(cwd)
        .env("WANG_HOME", tmp.join("home"))
        .env("TMP", tmp)
        .env("TEMP", tmp)
        .env_remove("WANG_PLUGIN")
        .env_remove("WANG_PLUGIN_ONCE")
        .env_remove("WANG_AOT_CC")
        .args(args)
        .output()
        .unwrap()
}

fn success(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout.clone()).unwrap()
}

fn slot(path: &str) -> String {
    format!("member-{:x}", Sha256::digest(path.as_bytes()))
}

fn native(dir: &Path, version: &str, expected: &str) {
    let packed: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(packed["package_version"], version);
    assert_eq!(packed["target"], "bin-aot");
    assert!(packed["retention"]["pe_runtime"].is_object());
    let exe = dir.join("overlap.exe");
    let bytes = fs::read(&exe).unwrap();
    assert_eq!(&bytes[..2], b"MZ");
    let header = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
    assert_eq!(&bytes[header..header + 6], b"PE\0\0\x64\x86");
    let result = Command::new(exe).output().unwrap();
    assert_eq!(success(&result), format!("{expected}\n"));
}

#[test]
fn shared_workspace_output_keeps_root_and_same_named_nested_members_independent() {
    let tmp = fresh();
    let ws = tmp.join("ws");
    write(
        &ws.join("wang.project.toml"),
        "[workspace]\nmembers = [\".\"]\n",
    );
    project(&ws, "0.1.0", "root");
    project(&ws.join("apps/a"), "0.2.0", "alpha");
    project(&ws.join("apps/b"), "0.3.0", "beta");
    let out = tmp.join("out");
    let args = [
        "build",
        ".",
        "--all",
        "--no-plugins",
        "-o",
        out.to_str().unwrap(),
    ];
    let one = success(&cli(&ws, &tmp, &args));
    assert!(
        one.contains("workspace: 3 member(s), 3 ok, 0 failed"),
        "{one}"
    );
    assert_eq!(one.matches("member output (").count(), 3, "{one}");
    native(&out.join("workspace-root"), "0.1.0", "root");
    native(&out.join(slot("apps/a")), "0.2.0", "alpha");
    native(&out.join(slot("apps/b")), "0.3.0", "beta");
    assert!(!out.join("overlap.exe").exists());
    assert!(!out.join("wang.pack.json").exists());

    let paths = |s: &str| {
        s.lines()
            .filter(|line| line.starts_with("member output ("))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let again = success(&cli(&ws, &tmp, &args));
    assert_eq!(paths(&one), paths(&again));
    native(&out.join(slot("apps/a")), "0.2.0", "alpha");

    let default = success(&cli(&ws, &tmp, &["build", ".", "--all", "--no-plugins"]));
    assert!(
        default.contains("workspace: 3 member(s), 3 ok, 0 failed"),
        "{default}"
    );
    native(&ws.join("build"), "0.1.0", "root");
    native(&ws.join("apps/a/build"), "0.2.0", "alpha");
    native(&ws.join("apps/b/build"), "0.3.0", "beta");
}

#[test]
fn workspace_output_preflights_all_slots_before_hooks_or_artifacts() {
    let tmp = fresh();
    let ws = tmp.join("ws");
    write(
        &ws.join("wang.project.toml"),
        "[workspace]\nmembers = [\".\"]\n",
    );
    project(&ws, "0.1.0", "root");
    project(&ws.join("nested"), "0.2.0", "child");
    let out = tmp.join("out");
    let blocked = out.join(slot("nested"));
    write(&blocked, "ordinary preexisting file");
    let result = cli(
        &ws,
        &tmp,
        &[
            "build",
            ".",
            "--all",
            "--no-plugins",
            "-o",
            out.to_str().unwrap(),
        ],
    );
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("not a plain directory"));
    assert!(
        result.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    assert!(!out.join("workspace-root").exists());
    assert_eq!(
        fs::read_to_string(blocked).unwrap(),
        "ordinary preexisting file"
    );
}

#[test]
fn one_member_and_no_workspace_keep_the_explicit_output_directory() {
    let tmp = fresh();
    let ws = tmp.join("ws");
    write(
        &ws.join("wang.project.toml"),
        "[workspace]\nmembers = [\"solo\"]\n",
    );
    project(&ws.join("solo"), "0.1.0", "solo");
    project(&tmp.join("local"), "0.2.0", "local");
    for (cwd, version, label) in [
        (&ws, "0.1.0", "solo"),
        (&tmp.join("local"), "0.2.0", "local"),
    ] {
        let out = tmp.join(label);
        let result = cli(
            cwd,
            &tmp,
            &[
                "build",
                ".",
                "--all",
                "--no-plugins",
                "-o",
                out.to_str().unwrap(),
            ],
        );
        assert!(!success(&result).contains("member output ("));
        native(&out, version, label);
    }
}
