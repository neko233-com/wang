use std::fs;
use std::path::PathBuf;

use wang_core::testing::discover_test_files;

#[cfg(any(unix, windows))]
#[test]
fn discovery_does_not_follow_parent_loops_or_aliases() {
    #[cfg(unix)]
    use std::os::unix::fs::{symlink as link_dir, symlink as link_file};
    #[cfg(windows)]
    use std::os::windows::fs::{symlink_dir as link_dir, symlink_file as link_file};

    let root = temp_root("links");
    touch(&root, "sub/original.test.wang");
    if let Err(e) = link_dir("..", root.join("sub/parent")) {
        fs::remove_dir_all(&root).unwrap();
        if cfg!(windows) && e.raw_os_error() == Some(1314) {
            return; // Windows host lacks the symlink creation privilege.
        }
        panic!("cannot create parent link: {e}");
    }
    link_file("original.test.wang", root.join("sub/alias.test.wang")).unwrap();
    let files = discover_test_files(&root).unwrap();
    assert_eq!(names(&root, &files), vec!["sub/original.test.wang"]);
    fs::remove_dir_all(&root).unwrap();
}

fn temp_root(tag: &str) -> PathBuf {
    let mut root = std::env::temp_dir();
    root.push(format!(
        "wang-discover-test-{}-{}-{}",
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

fn touch(root: &std::path::Path, rel: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "").unwrap();
}

fn names(root: &std::path::Path, files: &[PathBuf]) -> Vec<String> {
    files
        .iter()
        .map(|p| p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"))
        .collect()
}

#[test]
fn discovers_nested_test_files_and_skips_build_dirs() {
    let root = temp_root("nested");
    touch(&root, "a.test.wang");
    touch(&root, "sub/b.test.wang");
    touch(&root, "sub/deep/c.test.wang");
    // Non-test Wang files are ignored.
    touch(&root, "plain.wang");
    touch(&root, "sub/other.wang");
    // Skipped directories.
    touch(&root, "target/x.test.wang");
    touch(&root, "build/y.test.wang");
    touch(&root, "build-extra/z.test.wang");
    touch(&root, "dist/d.test.wang");
    touch(&root, "node_modules/n.test.wang");
    touch(&root, ".git/g.test.wang");
    touch(&root, ".worktrees/w.test.wang");

    let files = discover_test_files(&root).unwrap();
    let got = names(&root, &files);

    assert_eq!(
        got,
        vec![
            "a.test.wang".to_string(),
            "sub/b.test.wang".to_string(),
            "sub/deep/c.test.wang".to_string(),
        ]
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn results_are_sorted_by_path_string() {
    let root = temp_root("sort");
    // Create in deliberately scrambled order.
    touch(&root, "z.test.wang");
    touch(&root, "m.test.wang");
    touch(&root, "a.test.wang");

    let files = discover_test_files(&root).unwrap();
    let got = names(&root, &files);

    let mut expected = got.clone();
    expected.sort();
    assert_eq!(got, expected);
    assert_eq!(got, vec!["a.test.wang", "m.test.wang", "z.test.wang"]);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn single_file_input_is_returned_verbatim() {
    let root = temp_root("single");
    let file = root.join("entry.wang");
    fs::write(&file, "").unwrap();

    let files = discover_test_files(&file).unwrap();
    assert_eq!(files, vec![file.clone()]);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn empty_directory_yields_no_files() {
    let root = temp_root("empty");
    let files = discover_test_files(&root).unwrap();
    assert!(files.is_empty());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn missing_path_returns_error() {
    let root = temp_root("missing");
    let _ = fs::remove_dir_all(&root);
    let result = discover_test_files(&root);
    assert!(result.is_err());
}
