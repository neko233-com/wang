//! Real stock CLI packaging refusal; does not execute its produced images.
#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::os::windows::{ffi::OsStrExt, io::AsRawHandle};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs};
use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};

const MANIFEST: &str = "[package]\nname='pack-slot'\nversion='1.0.0'\nentry='main.wang'\n";
const V1: &str = "fn main() { Io.Println(\"pack slot generation 11\"); }";
const V2: &str = "fn main() { Io.Println(\"pack slot generation 22\"); }";
const OLD_MARK: &[u8] = b"pack slot generation 11";
const NEW_MARK: &[u8] = b"pack slot generation 22";
const BINARIES: [&str; 2] = ["pack-slot.exe", "pack-slot.obj"];
const SLOT: &str = "wang.pack.json";
const KEEP: &str = "saved-v1.pack.json";
const SENTINEL: &str = "leave-this-alone.txt";

struct Fixture(PathBuf);

impl Fixture {
    fn build(&self, tag: &str, expected: i32) -> windows_job::Capture {
        let home = self.0.join(format!("home-{tag}"));
        fs::create_dir(&home).unwrap();
        let system = PathBuf::from(env::var_os("SystemRoot").unwrap());
        let mut vars = BTreeMap::<&str, OsString>::new();
        for key in ["HOME", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "TEMP", "TMP", "WANG_HOME"] {
            vars.insert(key, home.clone().into());
        }
        vars.insert("PATH", system.join("System32").into());
        vars.insert("SYSTEMROOT", system.clone().into());
        vars.insert("WINDIR", system.into());
        vars.insert("GIT_ALLOW_PROTOCOL", "none".into());
        let mut environment = Vec::new();
        for (key, value) in vars {
            environment.extend(OsStr::new(key).encode_wide());
            environment.push('=' as u16);
            environment.extend(value.encode_wide());
            environment.push(0);
        }
        environment.push(0);

        let mut image = windows_job::Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
        image.cwd = Some(&self.0);
        image.tail = "build . --no-plugins -o outputs";
        image.environment = Some(&environment);
        let capture = image.capture(Some(Duration::from_secs(20))).unwrap();
        let stderr = String::from_utf8_lossy(&capture.stderr);
        assert!(capture.issues.is_empty(), "{tag}: {:?} {stderr}", capture.issues);
        assert_eq!(capture.status.as_ref().and_then(|s| s.code()), Some(expected), "{tag}: {stderr}");
        capture
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("owned pack-slot fixture retained at {}", self.0.display());
            return;
        }
        let Ok(temp) = env::temp_dir().canonicalize() else { return };
        if !self.0.canonicalize().is_ok_and(|p| p.parent() == Some(temp.as_path())) { return; }
        let out = self.0.join("outputs");
        for leaf in BINARIES.into_iter().chain([SLOT, KEEP]) {
            let _ = fs::remove_file(out.join(leaf));
        }
        let _ = fs::remove_file(out.join(SLOT).join(SENTINEL));
        let _ = fs::remove_dir(out.join(SLOT));
        let _ = fs::remove_dir(out);
        for tag in ["initial", "blocked", "restored"] {
            let _ = fs::remove_dir(self.0.join(format!("home-{tag}")));
        }
        for leaf in ["wang.toml", "main.wang"] { let _ = fs::remove_file(self.0.join(leaf)); }
        let _ = fs::remove_dir(&self.0);
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Observed {
    id: (u32, u32, u32),
    bytes: Vec<u8>,
    sha256: [u8; 32],
}

fn observe(path: &Path) -> Observed {
    const LIMIT: u64 = 2 * 1024 * 1024;
    let file = fs::File::open(path).unwrap();
    let len = file.metadata().unwrap().len();
    assert!((1..=LIMIT).contains(&len));
    // SAFETY: the open File owns this live handle, and Win32 fills one POD.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    assert_ne!(unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) }, 0);
    assert_ne!((info.nFileIndexHigh, info.nFileIndexLow), (0, 0));
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(LIMIT + 1).read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.len() as u64, len);
    Observed {
        id: (info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow),
        sha256: Sha256::digest(&bytes).into(),
        bytes,
    }
}

fn require_generation(out: &Path, expected: &[u8], other: &[u8]) -> [Observed; 2] {
    let snapshots = BINARIES.map(|leaf| observe(&out.join(leaf)));
    for file in &snapshots {
        assert!(file.bytes.windows(expected.len()).any(|w| w == expected));
        assert!(!file.bytes.windows(other.len()).any(|w| w == other));
    }
    let pack: serde_json::Value = serde_json::from_slice(&fs::read(out.join(SLOT)).unwrap()).unwrap();
    assert_eq!(pack["format"], "wang-pack/1");
    assert_eq!(pack["target"], "bin-aot");
    let retention = &pack["retention"];
    assert_eq!(retention["triple"], "x86_64-pc-windows-msvc");
    assert_eq!(retention["plugins"], false);
    assert_eq!(retention["image"]["appended_bytes"], 0);
    snapshots
}

#[test]
fn ordinary_win64_build_refuses_an_invalid_pack_slot_before_replacing_native_outputs() {
    let f = Fixture(support::exclusive_temp_dir("native-pack-slot"));
    let out = f.0.join("outputs");
    fs::write(f.0.join("wang.toml"), MANIFEST).unwrap();
    fs::write(f.0.join("main.wang"), V1).unwrap();
    let first = f.build("initial", 0);
    assert!(first.stderr.is_empty());
    let previous = require_generation(&out, OLD_MARK, NEW_MARK);
    let old_pack = observe(&out.join(SLOT));

    fs::rename(out.join(SLOT), out.join(KEEP)).unwrap();
    fs::create_dir(out.join(SLOT)).unwrap();
    fs::write(out.join(SLOT).join(SENTINEL), b"untouched").unwrap();
    let sentinel = observe(&out.join(SLOT).join(SENTINEL));
    fs::write(f.0.join("main.wang"), V2).unwrap();

    let blocked = f.build("blocked", 1);
    assert!(blocked.stdout.is_empty());
    let stderr = String::from_utf8(blocked.stderr).unwrap();
    assert!(stderr.contains("E_NATIVE_OUTPUT_SLOT: pack report is not a regular file"), "{stderr}");
    assert_eq!(BINARIES.map(|leaf| observe(&out.join(leaf))), previous);
    assert_eq!(observe(&out.join(KEEP)), old_pack);
    assert_eq!(observe(&out.join(SLOT).join(SENTINEL)), sentinel);
    assert_eq!(fs::read_dir(out.join(SLOT)).unwrap().count(), 1);

    fs::remove_file(out.join(SLOT).join(SENTINEL)).unwrap();
    fs::remove_dir(out.join(SLOT)).unwrap();
    fs::rename(out.join(KEEP), out.join(SLOT)).unwrap();
    let restored = f.build("restored", 0);
    assert!(restored.stderr.is_empty());
    let new = require_generation(&out, NEW_MARK, OLD_MARK);
    assert_ne!(new[0].sha256, previous[0].sha256);
    assert_ne!(new[1].sha256, previous[1].sha256);
}
