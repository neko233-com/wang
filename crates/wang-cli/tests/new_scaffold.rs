use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before epoch")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("wang-cli-{name}-{}-{nanos}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("clean scratch dir");
    }
    dir
}

fn wang() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wang"))
}

#[test]
fn new_package_scaffold_runs() {
    let dir = scratch("new-package");
    let created = wang()
        .arg("new")
        .arg(&dir)
        .output()
        .expect("run wang new");
    assert!(created.status.success(), "wang new failed: {:?}", created);

    let run = wang()
        .arg("run")
        .arg(dir.join("src").join("main.wang"))
        .output()
        .expect("run scaffold");
    assert!(
        run.status.success(),
        "scaffold does not run: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        String::from_utf8_lossy(&run.stdout).contains("hello from"),
        "unexpected scaffold output: {:?}",
        String::from_utf8_lossy(&run.stdout)
    );
    let ignore = std::fs::read_to_string(dir.join(".gitignore")).expect("read .gitignore");
    assert!(
        !ignore.contains("wang.lock"),
        "scaffold must not ignore the lock file: {ignore}"
    );
    let manifest = std::fs::read_to_string(dir.join("wang.toml")).expect("read wang.toml");
    for line in manifest.lines().filter(|line| line.starts_with("name = ")) {
        assert!(
            !line.contains('-'),
            "package name must be a valid Wang identifier: {line}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_library_scaffold_checks() {
    let dir = scratch("new-library");
    let created = wang()
        .arg("new")
        .arg(&dir)
        .arg("--lib")
        .output()
        .expect("run wang new --lib");
    assert!(
        created.status.success(),
        "wang new --lib failed: {:?}",
        created
    );

    let check = wang()
        .arg("check")
        .arg(dir.join("src").join("lib.wang"))
        .output()
        .expect("check library scaffold");
    assert!(
        check.status.success(),
        "library scaffold does not check: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
}
