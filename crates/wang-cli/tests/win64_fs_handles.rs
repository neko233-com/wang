//! Sequential fs/io behavior in the VM and a real self-linked Windows product.
#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use object::{Architecture, BinaryFormat, Object};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs};
use windows_job::{Capture, Image};

const CLI: &str = env!("CARGO_BIN_EXE_wang");

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let Ok(parent) = fs::canonicalize(env::temp_dir()) else {
            return;
        };
        if fs::canonicalize(&self.0).is_ok_and(|p| p.parent() == Some(parent.as_path())) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

fn run(dir: &Path, exe: &Path, args: &str) -> Capture {
    let mut vars: BTreeMap<&str, OsString> = BTreeMap::new();
    for key in ["SYSTEMROOT", "WINDIR", "PATH", "USERPROFILE", "LOCALAPPDATA"] {
        if let Some(value) = env::var_os(key) {
            vars.insert(key, value);
        }
    }
    vars.insert("TEMP", dir.as_os_str().to_owned());
    vars.insert("TMP", dir.as_os_str().to_owned());
    vars.insert("WANG_HOME", dir.join("home").into());
    let mut block = Vec::new();
    for (key, value) in vars {
        block.extend(key.encode_utf16());
        block.push(b'=' as u16);
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);
    let mut image = Image::new(exe);
    image.tail = args;
    image.cwd = Some(dir);
    image.environment = Some(&block);
    let output = image.capture(Some(Duration::from_secs(20))).unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(output.issues.is_empty(), "{args}: {:?} {err}", output.issues);
    assert_eq!(output.status.unwrap().code(), Some(0), "{args}: {err}");
    output
}

fn build(dir: &Path) -> PathBuf {
    run(dir, Path::new(CLI), "build main.wang --no-plugins -o native");
    let out = dir.join("native");
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object());
    let file = pack["retention"]["image"]["file"].as_str().unwrap();
    assert_eq!(
        Path::new(file).file_name().and_then(|s| s.to_str()),
        Some(file)
    );
    let exe = out.join(file);
    let bytes = fs::read(&exe).unwrap();
    let pe = object::File::parse(bytes.as_slice()).unwrap();
    assert_eq!(pe.format(), BinaryFormat::Pe);
    assert_eq!(pe.architecture(), Architecture::X86_64);
    eprintln!("file handles PE SHA-256 {:X}", Sha256::digest(&bytes));
    exe
}

fn workspace(root: &Path, stage: &str) -> PathBuf {
    let dir = root.join(stage);
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("mesh.bin"), b"0123456789").unwrap();
    dir
}

fn check_streams(dir: &Path, exe: &Path, args: &str) {
    fs::write(dir.join("output.bin"), b"must truncate").unwrap();
    let output = run(dir, exe, args);
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    assert_eq!(output.stdout, b"file handles: streams locks and 130 opens ok\n");
    assert_eq!(fs::read(dir.join("mesh.bin")).unwrap(), b"0123456789");
    assert_eq!(fs::read(dir.join("output.bin")).unwrap(), b"abcd");
    assert!(fs::read(dir.join("owner.lock")).unwrap().is_empty());
    eprintln!(
        "{} streams stdout SHA-256 {:X}; original, write+append and lock bytes checked",
        if args.is_empty() { "PE" } else { "VM" },
        Sha256::digest(&output.stdout)
    );
}

#[test]
fn sequential_handles_are_typed_and_retired_before_slot_reuse() {
    let scratch = Scratch(support::exclusive_temp_dir("win64-fs-handles"));
    let source = workspace(&scratch.0, "source");
    fs::write(
        source.join("main.wang"),
        include_str!("support/win64_fs_handles.wang"),
    )
    .unwrap();
    check_streams(&source, Path::new(CLI), "run main.wang");
    let exe = build(&source);
    check_streams(&workspace(&scratch.0, "product"), &exe, "");

    // The 64-slot limit belongs to this Windows runtime, not the interpreter.
    let dir = workspace(&scratch.0, "capacity");
    fs::write(dir.join("preserve.bin"), b"keep").unwrap();
    let output = run(&dir, &exe, "capacity");
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    assert_eq!(output.stdout, b"file handles: 64 slots and retry ok\n");
    assert_eq!(fs::read(dir.join("mesh.bin")).unwrap(), b"0123456789");
    assert_eq!(fs::read(dir.join("preserve.bin")).unwrap(), b"keep");
    assert_eq!(fs::read(dir.join("recovered.bin")).unwrap(), b"ok");
    assert!(fs::read(dir.join("owner.lock")).unwrap().is_empty());
    for name in ["absent.bin", "absent.lock", "missing.bin"] {
        assert!(!dir.join(name).try_exists().unwrap(), "{name} was created");
    }
    eprintln!(
        "PE capacity stdout SHA-256 {:X}; original bytes, absence and retry checked",
        Sha256::digest(&output.stdout)
    );
}
