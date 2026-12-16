//! Stock build-bin authority check; generated VM bundles are never run.
#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs};

const INPUTS: [(&str, &str); 5] = [
    ("wang.toml", concat!(
        "[package]\nname='profile_authority'\nversion='1.0.0'\nentry='main.wang'\n",
        "[build]\nbefore='before.wang'\nafter='after.wang'\non_fail='on_fail.wang'\n",
        "[modules]\nallow=['Io']\n[modules.profiles.local]\nallow=['Io']\n"
    )),
    ("main.wang", "fn main() { Io.Println(\"profile-bundle-main\"); }"),
    ("before.wang", "fn main() { Io.Println(\"profile-before\"); }"),
    ("after.wang", "fn main() { Io.Println(\"profile-after\"); }"),
    ("on_fail.wang", "fn main() { Io.Println(\"profile-on-fail\"); }"),
];

struct Fixture(PathBuf);

impl Fixture {
    fn build(&self, profile: &str, expected_status: i32) -> windows_job::Capture {
        assert!(matches!(profile, "typo" | "local"));
        let home = self.0.join("private-home");
        let system = PathBuf::from(env::var_os("SystemRoot").unwrap());
        let mut vars = BTreeMap::<&str, OsString>::new();
        for key in ["APPDATA", "HOME", "LOCALAPPDATA", "TEMP", "TMP", "USERPROFILE", "WANG_HOME"] {
            vars.insert(key, home.clone().into());
        }
        vars.insert("PATH", system.join("System32").into());
        vars.insert("SYSTEMROOT", system.clone().into());
        vars.insert("WINDIR", system.into());
        vars.insert("GIT_ALLOW_PROTOCOL", "none".into());

        let mut block = Vec::new();
        for (key, value) in vars {
            block.extend(OsStr::new(key).encode_wide());
            block.push('=' as u16);
            block.extend(value.encode_wide());
            block.push(0);
        }
        block.push(0);

        let tail = format!("build-bin . --backend vm --no-plugins --profile {profile} -o products");
        let mut image = windows_job::Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
        image.cwd = Some(&self.0);
        image.tail = &tail;
        image.environment = Some(&block);
        let capture = image.capture(Some(Duration::from_secs(20))).unwrap();
        let stderr = String::from_utf8_lossy(&capture.stderr);
        assert!(capture.issues.is_empty(), "{profile}: {:?} {stderr}", capture.issues);
        assert_eq!(capture.status.as_ref().and_then(|s| s.code()), Some(expected_status), "{profile}: {stderr}");
        capture
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("owned lifecycle fixture retained at {}", self.0.display());
            return;
        }
        let Ok(temp) = env::temp_dir().canonicalize() else { return };
        if !self.0.canonicalize().is_ok_and(|path| path.parent() == Some(temp.as_path())) { return; }
        let products = self.0.join("products");
        for leaf in ["profile_authority.exe", "wang.pack.json"] {
            let _ = fs::remove_file(products.join(leaf));
        }
        let _ = fs::remove_dir(products);
        let _ = fs::remove_dir(self.0.join("private-home"));
        for (leaf, _) in INPUTS { let _ = fs::remove_file(self.0.join(leaf)); }
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
fn build_bin_rejects_an_unknown_profile_before_lifecycle_or_output() {
    let f = Fixture(support::exclusive_temp_dir("build-bin-profile-authority"));
    fs::create_dir(f.0.join("private-home")).unwrap();
    for (leaf, content) in INPUTS { fs::write(f.0.join(leaf), content).unwrap(); }

    let refused = f.build("typo", 1);
    let stderr = String::from_utf8(refused.stderr).unwrap();
    assert!(stderr.contains("unknown module profile `typo`; available profiles: local"), "{stderr}");
    assert!(refused.stdout.is_empty(), "unauthorized hook output: {:?}", refused.stdout);
    assert!(!f.0.join("products").exists());

    let accepted = f.build("local", 0);
    assert!(accepted.stderr.is_empty(), "{:?}", accepted.stderr);
    let stdout = String::from_utf8(accepted.stdout).unwrap();
    let lines: Vec<_> = stdout.lines().collect();
    let [before, bundle, after] = lines.as_slice() else { panic!("{stdout}") };
    assert_eq!(*before, "profile-before");
    assert!(bundle.starts_with("wang-bin: wrote "), "{stdout}");
    assert_eq!(*after, "profile-after");
    let outputs = f.0.join("products");
    let executable = outputs.join("profile_authority.exe");
    let mut image = fs::File::open(executable).unwrap();
    let mut prefix = [0; 2];
    image.read_exact(&mut prefix).unwrap();
    assert_eq!(&prefix, b"MZ");
    const TRAILER: u64 = 24;
    let mut footer = [0; TRAILER as usize];
    let payload_end = image.seek(SeekFrom::End(-(TRAILER as i64))).unwrap();
    image.read_exact(&mut footer).unwrap();
    assert_eq!(&footer[8..], b"WANGBIN\x01\0\0\0\0\0\0\0\0");
    let len = u64::from_le_bytes(footer[..8].try_into().unwrap());
    assert!((1..=65536).contains(&len));
    let start = payload_end.checked_sub(len).unwrap();
    assert_eq!(start, fs::metadata(env!("CARGO_BIN_EXE_wang")).unwrap().len());
    image.seek(SeekFrom::Start(start)).unwrap();
    let mut payload = vec![0; len as usize];
    image.read_exact(&mut payload).unwrap();
    let main = b"profile-bundle-main";
    assert!(payload.windows(main.len()).any(|window| window == main));
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(outputs.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(manifest["format"], "wang-pack/1");
    assert_eq!(manifest["package"], "profile_authority");
    assert_eq!(manifest["target"], "bin");
}
