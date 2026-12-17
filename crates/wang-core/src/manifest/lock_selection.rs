use super::{LockFile, LockPackage, LockSelector, LOCK_VERSION};

fn row(name: &str, git: Option<&str>, tag: &str) -> LockPackage {
    LockPackage {
        name: name.to_owned(),
        git: git.map(str::to_owned),
        selector: git.map(|_| LockSelector::Tag),
        tag: git.map(|_| tag.to_owned()),
        subdir: None,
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

#[test]
fn v3_member_identity_never_reuses_the_root_lock_row() {
    let mut member = row("game", Some("one"), "v1");
    member.subdir = Some("libs/math".into());
    let legacy = LockFile { version: LOCK_VERSION, packages: vec![member] };
    assert!(legacy.encode().unwrap_err().contains("invalid wang.lock Git member"));
    let LockFile { mut packages, .. } = legacy;
    packages.push(row("game", Some("one"), "v1"));
    let mut current = LockFile { version: super::MEMBER_LOCK_VERSION, packages };
    assert!(current.encode().is_ok());
    assert!(current.git_entry("game", "one").unwrap().unwrap().subdir.is_none());
    assert_eq!(current.git_entry_at("game", "one", Some("libs/math")).unwrap()
        .unwrap().subdir.as_deref(), Some("libs/math"));
    assert!(current.git_entry_at("game", "one", Some("libs/Math")).unwrap().is_none());
    current.packages.push(row("game", Some("one"), "different"));
    assert!(current.encode().unwrap_err().contains("ambiguous wang.lock entries"));
}

#[test]
fn member_config_requires_one_normal_named_source_and_refuses_flat_fallback() {
    for invalid in [
        "git='https://example.org/game', subdir='libs/math'",
        "git='https://example.org/game', git_package={origin='file:///fixed',branch='main',subdir='lib'}",
        "git_package={origin='file:///fixed',subdir='lib'}",
        "git_package={origin='file:///fixed',branch='main',tag='v1',subdir='lib'}",
        "git_package={origin='file:///fixed',branch='main',subdir='lib/../math'}",
        "git_package={origin='file:///fixed',branch='main',subdir='CON/data'}",
        "git_package={origin='file:///fixed',branch='main',subdir='/libs/math'}",
    ] {
        let text = format!("[package]\nname='app'\n[dependencies]\nmath={{{invalid}}}\n");
        let message = super::Manifest::parse(std::path::Path::new("wang.toml"), &text).unwrap_err();
        assert!(message.contains("E_GIT_PACKAGE_DECLARATION"), "{invalid}: {message}");
    }
}
