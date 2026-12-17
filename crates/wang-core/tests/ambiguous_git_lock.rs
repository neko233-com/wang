//! One isolated Windows test binary: no live Git cache, repository, network
//! or Wang subprocess is needed to exercise selection before resolution.
#![cfg(windows)]

use std::{fs, path::PathBuf};
use wang_core::driver::{build_project, SourceWatchSession};
use wang_core::manifest::{resolve_all, Project};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        for file in ["wang.toml", "main.wang", "wang.lock", "blocked-home", "local/wang.toml", "local/lib.wang"] {
            let _ = fs::remove_file(self.0.join(file));
        }
        let _ = fs::remove_dir(self.0.join("local"));
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
fn git_lock_selection_is_unambiguous_before_cache_access() {
    let root = std::env::temp_dir().join(format!("wang-git-pin-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let _fixture = Fixture(root.clone());
    // Force a deterministic, offline error if a regression touches the cache.
    // This executable contains no other tests and leaves its parent untouched.
    let blocked = root.join("blocked-home");
    fs::write(&blocked, "not a directory").unwrap();
    std::env::set_var("WANG_HOME", &blocked);
    let lock_path = root.join("wang.lock");
    let manifest = concat!(
        "[package]\nname = 'app'\nentry = 'main.wang'\n",
        "[dependencies]\nsample = { git = '../local-only.git', tag = 'v1' }\n",
    );
    fs::write(root.join("wang.toml"), manifest).unwrap();
    fs::write(root.join("main.wang"), "import sample; fn main() {}").unwrap();
    let project = Project::discover(&root).unwrap();
    let row = |name: &str, git: &str, tag: &str, hash: &str| {
        format!("[[packages]]\nname='{name}'\ngit='{git}'\ntag='{tag}'\ncommit='{hash}'\n")
    };
    let a = row("sample", "../local-only.git", "v1", &"a".repeat(40));
    let b = row("sample", "../local-only.git", "v2", &"b".repeat(40));
    let no_commit = "[[packages]]\nname='sample'\ngit='../local-only.git'\n".to_owned();
    let expected = "ambiguous wang.lock entries for dependency sample";
    let mut watcher = SourceWatchSession::default();

    for (first, second) in [(&a, &b), (&b, &a), (&a, &a), (&a, &no_commit)] {
        let lock = format!("version = 1\n{first}{second}");
        fs::write(&lock_path, &lock).unwrap();
        for update in [false, true] {
            let error = resolve_all(&project, update).unwrap_err();
            assert!(error.contains(expected), "{error}");
            assert_eq!(fs::read_to_string(&lock_path).unwrap(), lock);
        }
        for error in [
            build_project(&project, None).err().unwrap(),
            watcher.build_project(&project, None).err().unwrap(),
        ] {
            assert!(error.iter().any(|d| d.message.contains(expected)), "{error:?}");
        }
    }
    assert_eq!(watcher.check_stats().checks, 0, "bad lock reached the checker");

    // A unique row for a different selector is still stale: don't touch cache.
    for stale in [&b, &a.replace("tag='v1'\n", "")] {
        let lock = format!("version = 1\n{stale}");
        fs::write(&lock_path, &lock).unwrap();
        let expected = "wang.lock reference does not match dependency sample";
        let error = resolve_all(&project, false).unwrap_err();
        assert!(error.contains(expected), "{error}");
        for error in [
            build_project(&project, None).err().unwrap(),
            watcher.build_project(&project, None).err().unwrap(),
        ] {
            assert!(error.iter().any(|d| d.message.contains(expected)), "{error:?}");
        }
        assert_eq!(fs::read_to_string(&lock_path).unwrap(), lock);
    }
    assert_eq!(watcher.check_stats().checks, 0, "stale pin reached the checker");

    // Same spelling across ref kinds is not identity. Malformed v2 rows
    // and ambiguous named v1 pins must not even reach the blocked cache.
    for (version, selector, spelling, expected) in [
        (1, "", "tag='v1'", "legacy named Git pin"),
        (2, "selector='branch'", "tag='v1'", "wang.lock reference does not match"),
        (2, "selector='head'", "tag='v1'", "invalid wang.lock selector"),
        (2, "selector='tag'", "", "invalid wang.lock selector"),
        (2, "selector='branch'", "tag='../../escape'", "invalid wang.lock selector"),
    ] {
        let row = a.replace("tag='v1'", &format!("{selector}\n{spelling}"));
        let lock = format!("version = {version}\n{row}");
        fs::write(&lock_path, &lock).unwrap();
        let error = resolve_all(&project, false).unwrap_err();
        assert!(error.contains(expected), "{error}");
        assert_eq!(fs::read_to_string(&lock_path).unwrap(), lock);
    }

    // Neither a different name nor a different origin is a duplicate.
    let other_name = row("other", "../local-only.git", "v1", &"c".repeat(40));
    let other_git = row("sample", "../different.git", "v1", &"d".repeat(40));
    let rows = format!("{a}{other_name}{other_git}").replace("tag='v1'", "selector='tag'\ntag='v1'");
    fs::write(&lock_path, format!("version = 2\n{rows}")).unwrap();
    let error = resolve_all(&project, false).unwrap_err();
    assert!(error.contains("cannot create package cache"), "{error}");

    // A local override does not select dormant Git metadata or its duplicate rows.
    fs::create_dir(root.join("local")).unwrap();
    fs::write(root.join("local/wang.toml"), "[package]\nname='lib'\nentry='lib.wang'\n").unwrap();
    fs::write(root.join("local/lib.wang"), "pub fn number() -> int { return 42; }").unwrap();
    fs::write(root.join("wang.toml"), manifest.replace("tag = 'v1'", "tag = 'v1', path = 'local'")).unwrap();
    let duplicate = format!("version = 1\n{a}{b}");
    fs::write(&lock_path, &duplicate).unwrap();
    let local = Project::discover(&root).unwrap();
    for update in [false, true] {
        let resolved = resolve_all(&local, update).unwrap();
        assert_eq!(resolved, [root.join("local").canonicalize().unwrap()]);
    }
    assert!(build_project(&local, None).is_ok());
    assert!(watcher.build_project(&local, None).is_ok());
    assert_eq!(fs::read_to_string(&lock_path).unwrap(), duplicate);
    assert_eq!(fs::read_to_string(&blocked).unwrap(), "not a directory");
}
