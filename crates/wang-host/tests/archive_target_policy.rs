#![cfg(target_os = "windows")]

use std::ffi::CString;
use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use wang_core::driver::{self, Build};
use wang_core::wanglib;
use wang_host::wang_host_run;

struct OwnedArchive(PathBuf);
impl Drop for OwnedArchive {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn archive_target_windows_native_plugin_requires_server_before_running() {
    let name = format!(
        "wang-host-target-{}-{}.wanglib",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let path = std::env::temp_dir().join(name);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    let archive = OwnedArchive(path);
    let c_path = CString::new(archive.0.to_str().unwrap()).unwrap();
    let project = driver::build_sources(
        "main.wang",
        &[(
            "main.wang".into(),
            "fn main() -> int64 { return 19; }".into(),
        )],
    )
    .unwrap();
    let build = Build::from_checked(project, PathBuf::from("."), "main", "0.1.0");
    for (target, expected) in [("server", 19), ("app", 2), ("android", 2), ("ios", 2)] {
        let image = wanglib::encode_for(&build, target).unwrap();
        fs::write(&archive.0, image).unwrap();
        assert_eq!(wang_host_run(c_path.as_ptr()), expected, "{target}");
    }
    let server = String::from_utf8(wanglib::encode_for(&build, "server").unwrap()).unwrap();
    let field = "\"target\":\"server\",";
    assert!(server.contains(field));
    fs::write(&archive.0, server.replace(field, "")).unwrap();
    assert_eq!(
        wang_host_run(c_path.as_ptr()),
        19,
        "legacy no-target archive"
    );
}
