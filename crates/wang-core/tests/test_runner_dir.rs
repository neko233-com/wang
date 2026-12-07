use std::fs;
use std::path::PathBuf;

use wang_core::testing::{discover_test_files, run_tests};

fn temp_root(tag: &str) -> PathBuf {
    let mut root = std::env::temp_dir();
    root.push(format!(
        "wang-runner-test-{}-{}-{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn write_file(root: &std::path::Path, rel: &str, body: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, body).unwrap();
}

const OK_SOURCE: &str = r#"
@test
fn ok_case() {
    assert(1 + 1 == 2);
}

@skip
@test
fn skipped_case() {
    assert(false);
}
"#;

const OK_SOURCE_B: &str = r#"
@test
fn other_ok() {
    assert("wang".len() == 4);
}
"#;

#[test]
fn directory_mode_runs_each_discovered_file_and_succeeds() {
    let root = temp_root("dir");
    write_file(&root, "a.test.wang", OK_SOURCE);
    write_file(&root, "sub/b.test.wang", OK_SOURCE_B);
    // Non-test Wang file must be ignored by discovery.
    write_file(&root, "smoke.wang", "fn main() { io.println(\"hi\") }\n");
    // Skipped build output directory.
    write_file(&root, "target/c.test.wang", OK_SOURCE);

    let files = discover_test_files(&root).unwrap();
    let rel: Vec<String> = files
        .iter()
        .map(|p| p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(rel, vec!["a.test.wang", "sub/b.test.wang"]);

    // Directory mode: aggregates across files, all green.
    run_tests(&root, None, 4, false).unwrap();

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn single_file_mode_runs_named_file() {
    let root = temp_root("single");
    let file = root.join("one.test.wang");
    fs::write(&file, OK_SOURCE).unwrap();

    run_tests(&file, None, 4, false).unwrap();

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn empty_directory_reports_no_files_successfully() {
    let root = temp_root("empty");
    run_tests(&root, None, 4, false).unwrap();

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn failing_test_returns_error() {
    let root = temp_root("fail");
    write_file(
        &root,
        "bad.test.wang",
        r#"
@test
fn bad_case() {
    assert(1 == 2);
}
"#,
    );

    let result = run_tests(&root, None, 4, false);
    assert!(result.is_err());

    let _ = fs::remove_dir_all(&root);
}
