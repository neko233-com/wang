use super::{LockFile, LockPackage, LockSelector, LOCK_VERSION};

fn row(name: &str, git: Option<&str>, tag: &str) -> LockPackage {
    LockPackage {
        name: name.to_owned(),
        git: git.map(str::to_owned),
        selector: git.map(|_| LockSelector::Tag),
        tag: git.map(|_| tag.to_owned()),
        commit: git.map(|_| "a".repeat(40)),
    }
}

#[test]
fn generated_lock_refuses_cross_parent_collisions_but_allows_distinct_keys() {
    let mut lock = LockFile {
        version: LOCK_VERSION,
        packages: vec![
            row("lib", Some("one"), "v1"),
            row("lib", Some("two"), "v1"),
            row("sibling", Some("one"), "v1"),
            row("lib", None, ""),
            row("lib", None, ""),
        ],
    };
    let text = lock.encode().unwrap();
    assert_eq!(text, toml::to_string_pretty(&lock).unwrap());
    assert_eq!(lock.git_entry("lib", "two").unwrap().unwrap().tag.as_deref(), Some("v1"));
    assert!(lock.git_entry("lib", "absent").unwrap().is_none());
    lock.packages.push(row("lib", Some("one"), "v2"));
    let error = lock.encode().unwrap_err();
    assert!(error.contains("ambiguous wang.lock entries for dependency lib"));
    assert_eq!(lock.git_entry("lib", "one").err().unwrap(), error);
}
