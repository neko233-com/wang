use std::path::{Path, PathBuf};
use std::process::Command;

/// Keep the archive outside each disposable sandbox, as for the source file.
pub fn build_archive(dir: &Path, source: &str) -> PathBuf {
    let output = Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(dir)
        .args(["build-lib", source, "-o", "app.wanglib"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    dir.join("app.wanglib")
}

/// The CLI reports archive installation on stderr before running the entry.
/// Strip only that banner, preserving all application output for exact checks.
pub fn app_stderr(stderr: &[u8], archive: bool) -> &[u8] {
    if !archive {
        return stderr;
    }
    assert!(stderr.starts_with(b"[wanglib] installed "), "{stderr:?}");
    let end = stderr
        .iter()
        .position(|&b| b == b'\n')
        .expect("missing banner newline");
    &stderr[end + 1..]
}
