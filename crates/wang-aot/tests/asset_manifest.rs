#[path = "../build_support/asset_manifest.rs"]
mod asset_manifest;

use asset_manifest::{discover, missing_windows_objects, render};
use std::{fs, path::PathBuf};

struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "wang-asset-{}-{label}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // Only the direct files and empty test directories we created.
        for entry in fs::read_dir(&self.0).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                fs::remove_dir(path).unwrap();
            } else {
                fs::remove_file(path).unwrap();
            }
        }
        fs::remove_dir(&self.0).unwrap();
    }
}

#[test]
fn catalog_is_checkout_independent_and_standard_objects_win_prefix_matches() {
    let first = Scratch::new("one");
    let second = Scratch::new("two");
    let files = [
        "runtime-fs-x64-windows-backup.obj",
        "z.o",
        "runtime-fs-x64-windows.obj",
        "a.obj",
        "ignored.log",
    ];
    for name in files {
        fs::write(first.0.join(name), b"x").unwrap();
    }
    for name in files.into_iter().rev() {
        fs::write(second.0.join(name), b"x").unwrap();
    }
    fs::create_dir(first.0.join("directory.obj")).unwrap();
    let names = discover(&first.0).unwrap();
    assert_eq!(
        names,
        [
            "runtime-fs-x64-windows.obj",
            "a.obj",
            "runtime-fs-x64-windows-backup.obj",
            "z.o",
        ]
    );
    let source = render(&names);
    assert_eq!(source, render(&discover(&second.0).unwrap()));
    assert!(!source.contains(first.0.to_str().unwrap()));
    assert!(source.contains(r#"env!("CARGO_MANIFEST_DIR"), "/assets/""#));
}

#[test]
fn literal_escape_preserves_names_without_splicing_source() {
    let name = "é\\x\"\n.o".to_owned();
    let source = render(std::slice::from_ref(&name));
    assert_eq!(source.matches(&format!("{name:?}")).count(), 2);
    assert_eq!(source.lines().count(), 3);
}

#[test]
fn missing_is_not_the_same_as_an_invalid_directory() {
    let root = Scratch::new("missing");
    let path = root.0.join("assets");
    assert_eq!(discover(&path).unwrap(), Vec::<String>::new());
    fs::write(&path, b"not a directory").unwrap();
    assert!(discover(&path).is_err());
}

#[test]
fn missing_companions_are_named_until_the_complete_set_exists() {
    let mut names = vec!["runtime-fs-x64-windows.obj".to_owned()];
    assert_eq!(missing_windows_objects(&[]).len(), 4);
    assert_eq!(
        missing_windows_objects(&names),
        [
            "runtime-log-x64-windows.obj",
            "runtime-sync-x64-windows.obj",
            "runtime-types-x64-windows.obj",
        ]
    );
    names.extend(
        missing_windows_objects(&names)
            .into_iter()
            .map(String::from),
    );
    assert!(missing_windows_objects(&names).is_empty());
}
