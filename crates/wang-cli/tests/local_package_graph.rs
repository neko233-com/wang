//! One pre-enrolled read-only CLI check over an owned local dependency graph.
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
use std::time::Duration;
use std::{env, fs};
use windows_job::Image;

const DIRS: [&str; 6] = ["vendor", "vendor/left", "vendor/left/leaf", "vendor/right", "vendor/right/leaf", "temp"];
const FILES: [&str; 12] = [
    "wang.toml", "main.wang", "wang.lock",
    "vendor/left/wang.toml", "vendor/left/main.wang", "vendor/left/leaf/wang.toml",
    "vendor/left/leaf/main.wang", "vendor/right/wang.toml", "vendor/right/main.wang",
    "vendor/right/leaf/wang.toml", "vendor/right/leaf/main.wang", "vendor/right/leaf/wang.lock",
];

struct Owned(PathBuf);
impl Drop for Owned {
    fn drop(&mut self) {
        for path in FILES { let _ = fs::remove_file(self.0.join(path)); }
        for path in DIRS.into_iter().rev() { let _ = fs::remove_dir(self.0.join(path)); }
        let _ = fs::remove_dir(&self.0);
    }
}

fn write(root: &Path, path: &str, text: &str) {
    fs::write(root.join(path), text).unwrap();
}

fn package(root: &Path, folder: &str, name: &str, deps: &str, source: &str) {
    let dir = root.join(folder);
    write(&dir, "wang.toml", &format!(
        "[package]\nname='{name}'\nversion='0.1.0'\nentry='main.wang'\n{deps}"
    ));
    write(&dir, "main.wang", source);
}

fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut entries = BTreeMap::new();
    for dir in std::iter::once("").chain(DIRS) {
        for item in fs::read_dir(root.join(dir)).unwrap() {
            let item = item.unwrap();
            let kind = item.file_type().unwrap();
            assert!(kind.is_dir() || kind.is_file());
            let name = item.file_name().into_string().unwrap();
            let rel = if dir.is_empty() { name } else { format!("{dir}/{name}") };
            if kind.is_file() {
                entries.insert(rel, fs::read(item.path()).unwrap());
            } else {
                assert!(DIRS.contains(&rel.as_str()), "unexpected directory {rel}");
            }
        }
    }
    entries
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn query(root: &Path, tail: &str) -> windows_job::Capture {
    let mut envs = BTreeMap::<&str, OsString>::new();
    for key in ["SYSTEMROOT", "WINDIR"] {
        if let Some(value) = env::var_os(key) { envs.insert(key, value); }
    }
    for key in ["TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA", "WANG_HOME"] {
        envs.insert(key, root.join("temp").into());
    }
    envs.insert("PATH", "".into());
    envs.insert("GIT_ALLOW_PROTOCOL", "none".into());
    let mut block = Vec::new();
    for (key, value) in envs {
        block.extend(key.encode_utf16());
        block.push(b'=' as u16);
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);

    let mut pid = None;
    let mut watch = |current, _exited, _out: &[u8], _err: &[u8]| {
        if pid.replace(current).is_some_and(|previous| previous != current) {
            return Err(std::io::Error::other("unexpected graph query Job root change"));
        }
        Ok(false)
    };
    let mut image = Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
    image.tail = tail;
    image.cwd = Some(root);
    image.environment = Some(&block);
    image.watch = Some(&mut watch);
    let out = image.capture(Some(Duration::from_secs(12))).unwrap();
    assert!(pid.is_some() && out.issues.is_empty(), "{:?}", out.issues);
    out
}

#[test]
fn local_package_graph_keeps_transitive_names_separate_and_reports_consumed_locks() {
    let owned = Owned(support::exclusive_temp_dir("local-package-graph"));
    let root = &owned.0;
    for path in DIRS { fs::create_dir(root.join(path)).unwrap(); }
    package(root, "", "app",
        "[dependencies]\nleft={path='vendor/left'}\nright={path='vendor/right'}\n",
        "import left;\nimport right;\nfn main() { Io.Println(left.answer() + right.answer()); }\n");
    for (dir, value) in [("left", 3), ("right", 9)] {
        let local = format!("vendor/{dir}");
        package(root, &local, dir, "[dependencies]\nleaf={path='leaf'}\n",
            "import leaf;\npub fn answer() -> int32 { return leaf.value(); }\n");
        package(root, &format!("{local}/leaf"), "same-leaf", "",
            &format!("pub fn value() -> int32 {{ return {value}; }}\n"));
    }
    const TOP: &str = "version = 1\n";
    const RIGHT: &str = "version = 1\n# independent local witness\n";
    write(root, "wang.lock", TOP);
    write(root, "vendor/right/leaf/wang.lock", RIGHT);
    let original = snapshot(root);
    assert_eq!(original.len(), FILES.len());

    let out = query(root, "package-graph . --json");
    assert_eq!(out.status.and_then(|s| s.code()), Some(0));
    assert!(out.stderr.is_empty(), "{:?}", out.stderr);
    assert_eq!(snapshot(root), original);
    assert!(std::str::from_utf8(&out.stdout).unwrap().lines().count() == 1);
    let got: Value = serde_json::from_slice(&out.stdout).unwrap();
    let expected = json!({
        "format": "wang-package-graph/1", "ok": true, "diagnostics": [],
        "graph": {
            "entry": "m0",
            "packages": [
                {"id":"p0","root":".","name":"app","version":"0.1.0","lock_sha256":digest(TOP.as_bytes())},
                {"id":"p1","root":"vendor/left","name":"left","version":"0.1.0","lock_sha256":null},
                {"id":"p2","root":"vendor/left/leaf","name":"same-leaf","version":"0.1.0","lock_sha256":null},
                {"id":"p3","root":"vendor/right","name":"right","version":"0.1.0","lock_sha256":null},
                {"id":"p4","root":"vendor/right/leaf","name":"same-leaf","version":"0.1.0","lock_sha256":digest(RIGHT.as_bytes())}
            ],
            "modules": [
                {"id":"m0","package":"p0","kind":"local","file":"main.wang",
                 "imports":[{"alias":"left","target":"m1"},{"alias":"right","target":"m3"}]},
                {"id":"m1","package":"p1","kind":"local","file":"main.wang","imports":[{"alias":"leaf","target":"m2"}]},
                {"id":"m2","package":"p2","kind":"local","file":"main.wang","imports":[]},
                {"id":"m3","package":"p3","kind":"local","file":"main.wang","imports":[{"alias":"leaf","target":"m4"}]},
                {"id":"m4","package":"p4","kind":"local","file":"main.wang","imports":[]}
            ],
            "package_edges": [
                {"from":"m0","declared":"left","to":"m1"}, {"from":"m0","declared":"right","to":"m3"},
                {"from":"m1","declared":"leaf","to":"m2"}, {"from":"m3","declared":"leaf","to":"m4"}
            ]
        }
    });
    assert_eq!(got, expected);
}

#[test]
fn package_graph_declarations_distinguish_selection_without_resolving_unused_inputs() {
    let owned = Owned(support::exclusive_temp_dir("local-package-declarations"));
    let root = &owned.0;
    for path in DIRS { fs::create_dir(root.join(path)).unwrap(); }
    package(root, "", "app", "\
        [dependencies]\n\
        binary={path='missing-shadow'}\n\
        dormant={git='file:///not-a-resolved-origin',branch='unread-ref'}\n\
        left={path='vendor/left'}\n\
        missing={path='never-opened'}\n\
        'unsafe/key'={path='missing-private'}\n",
        "import left as chosen;\nimport binary;\nfn main() { Io.Println(chosen.answer()); }\n");
    package(root, "vendor/left", "left", "", "pub fn answer() -> int32 { return 3; }\n");
    let before = snapshot(root);

    let ordinary = query(root, "package-graph . --json");
    assert_eq!(ordinary.status.and_then(|s| s.code()), Some(0), "{:?}", ordinary.stderr);
    assert!(ordinary.stderr.is_empty(), "{:?}", ordinary.stderr);
    let ordinary: Value = serde_json::from_slice(&ordinary.stdout).unwrap();
    assert_eq!(ordinary["format"], "wang-package-graph/1");
    assert!(ordinary["graph"]["packages"][0].get("declarations").is_none());

    let projected = query(root, "package-graph . --declarations --json");
    assert_eq!(projected.status.and_then(|s| s.code()), Some(0), "{:?}", projected.stderr);
    assert!(projected.stderr.is_empty(), "{:?}", projected.stderr);
    let raw = std::str::from_utf8(&projected.stdout).unwrap();
    assert_eq!(raw.lines().count(), 1);
    for concealed in ["file://", "unread-ref", "missing-shadow", "never-opened", "unsafe/key", "missing-private"] {
        assert!(!raw.contains(concealed), "leaked {concealed}: {raw}");
    }
    let mut projected: Value = serde_json::from_str(raw).unwrap();
    assert_eq!(projected["format"], "wang-package-graph/declarations-1");
    assert_eq!(projected["graph"]["packages"][0]["declarations"], json!([
        {"name":"binary","source":"path","selected":false},
        {"name":"dormant","source":"git","selected":false},
        {"name":"left","source":"path","selected":true},
        {"name":"missing","source":"path","selected":false},
        {"name":null,"source":"path","selected":false}
    ]));
    assert_eq!(projected["graph"]["packages"][1]["declarations"], json!([]));
    for row in projected["graph"]["packages"].as_array_mut().unwrap() {
        row.as_object_mut().unwrap().remove("declarations");
    }
    projected["format"] = json!("wang-package-graph/1");
    assert_eq!(projected, ordinary, "declaration mode does not change checked edges or IDs");

    let conflict = query(root, "package-graph . --portable --declarations --json");
    assert_eq!(conflict.status.and_then(|s| s.code()), Some(2), "{:?}", conflict.stderr);
    assert!(conflict.stdout.is_empty(), "{:?}", conflict.stdout);
    let diagnostic = std::str::from_utf8(&conflict.stderr).unwrap();
    assert!(diagnostic.contains("--portable") && diagnostic.contains("--declarations"), "{diagnostic}");
    assert_eq!(snapshot(root), before);
}
