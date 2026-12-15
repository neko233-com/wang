//! One bounded local-only plan over same-name nested packages.
#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{env, fs};
use windows_job::Image;

const DIRS: [&str; 3] = ["nested", "nested/tool", "temp"];
const FIXTURE: [(&str, &str); 7] = [
    ("wang.project.toml", "[workspace]\nmembers=['.']\n"),
    ("wang.toml", concat!(
        "[package]\nname='same-name'\nversion='0.1.0'\nentry='main.wang'\n",
        "[build]\nbefore='hook.wang'\non_fail='hook.wang'\n",
        "[modules]\nallow=['Io']\ndeny=['Fs']\n",
        "[modules.profiles.local]\nallow=['Io','Fs']\n",
    )),
    ("main.wang", "fn main() { Io.Println(\"main must not run\"); }\n"),
    ("hook.wang", "fn main() { Io.Println(\"before hook must not run\"); }\n"),
    ("nested/tool/wang.toml", concat!(
        "[package]\nname='same-name'\nversion='0.1.0'\nentry='main.wang'\n",
        "[build]\nafter='hook.wang'\n",
        "[modules]\nallow=['Io','Math']\n",
        "[modules.profiles.local]\nallow=['Math','Io','Net']\ndeny=['Net']\n",
    )),
    ("nested/tool/main.wang", "fn main() { Io.Println(\"nested main must not run\"); }\n"),
    ("nested/tool/hook.wang", "fn main() { Io.Println(\"after hook must not run\"); }\n"),
];

struct Owned(PathBuf);
impl Drop for Owned {
    fn drop(&mut self) {
        for (file, _) in FIXTURE { let _ = fs::remove_file(self.0.join(file)); }
        for dir in DIRS.into_iter().rev() { let _ = fs::remove_dir(self.0.join(dir)); }
        let _ = fs::remove_dir(&self.0);
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Node {
    modified: SystemTime,
    bytes: Option<Vec<u8>>,
}

fn snapshot(root: &Path) -> BTreeMap<String, Node> {
    let mut entries = BTreeMap::new();
    for dir in std::iter::once("").chain(DIRS) {
        let path = root.join(dir);
        entries.insert(if dir.is_empty() { "." } else { dir }.into(), Node {
            modified: fs::metadata(&path).unwrap().modified().unwrap(),
            bytes: None,
        });
        for item in fs::read_dir(path).unwrap() {
            let item = item.unwrap();
            let name = item.file_name().into_string().unwrap();
            let rel = if dir.is_empty() { name } else { format!("{dir}/{name}") };
            let kind = item.file_type().unwrap();
            if kind.is_dir() {
                assert!(DIRS.contains(&rel.as_str()), "unexpected directory {rel}");
            } else {
                assert!(kind.is_file(), "unexpected owned path kind");
                entries.insert(rel, Node {
                    modified: item.metadata().unwrap().modified().unwrap(),
                    bytes: Some(fs::read(item.path()).unwrap()),
                });
            }
        }
    }
    entries
}

#[test]
fn plan_checks_two_local_members_without_creating_output_or_running_hooks() {
    let owned = Owned(support::exclusive_temp_dir("local-build-plan"));
    let root = &owned.0;
    for dir in DIRS { fs::create_dir(root.join(dir)).unwrap(); }
    for (file, input) in FIXTURE { fs::write(root.join(file), input).unwrap(); }
    let original = snapshot(root);
    assert_eq!(original.len(), 11);

    let mut vars = BTreeMap::<&str, OsString>::new();
    for key in ["SYSTEMROOT", "WINDIR"] {
        if let Some(value) = env::var_os(key) { vars.insert(key, value); }
    }
    for key in ["APPDATA", "HOME", "LOCALAPPDATA", "TEMP", "TMP", "TMPDIR", "USERPROFILE", "WANG_HOME"] {
        vars.insert(key, root.join("temp").into());
    }
    vars.insert("PATH", "".into());
    vars.insert("GIT_ALLOW_PROTOCOL", "none".into());
    let mut block = Vec::new();
    for (key, value) in vars {
        block.extend(key.encode_utf16());
        block.push(b'=' as u16);
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);

    let mut image = Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
    image.tail = "build . --all --out dist --plan --profile local --no-plugins";
    image.cwd = Some(root);
    image.environment = Some(&block);
    let captured = image.capture(Some(Duration::from_secs(12))).unwrap();
    assert!(captured.issues.is_empty(), "{:?}", captured.issues);
    assert_eq!(captured.status.and_then(|status| status.code()), Some(0));
    assert!(captured.stderr.is_empty(), "{:?}", captured.stderr);
    assert_eq!(snapshot(root), original);
    assert!(!root.join("dist").exists());
    assert_eq!(captured.stdout.last(), Some(&b'\n'));
    assert_eq!(captured.stdout.iter().filter(|&&byte| byte == b'\n').count(), 1);
    let slot = format!("dist/member-{:x}", Sha256::digest(b"nested/tool"));
    let gold = json!({
        "format": "wang-build-plan/1", "ok": true, "diagnostics": [],
        "plan": {
            "target": "native", "mode": "server", "profile": "local",
            "plugin_host_requested": false, "out": "dist",
            "members": [
                {"path":".","package":"same-name","output_dir":"dist/workspace-root",
                 "allowed_modules":["Io"],"denied_modules":["Fs"],
                 "hooks":{"before":true,"after":false,"on_fail":true}},
                {"path":"nested/tool","package":"same-name","output_dir":slot,
                 "allowed_modules":["Io","Math"],"denied_modules":["Net"],
                 "hooks":{"before":false,"after":true,"on_fail":false}}
            ]
        }
    });
    let actual: Value = serde_json::from_slice(&captured.stdout).unwrap();
    assert_eq!(actual, gold);
}
