//! Keep the explicit command target unless --all actually finds a workspace.
//! The tests only check, list groups and inspect archives; no Wang code runs.
use super::{cmd_build, cmd_check, cmd_test};
use std::{fs, io::ErrorKind, path::PathBuf};
use wang_core::{testing::TestOptions, wanglib};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let root = (0..128)
            .find_map(|slot| {
                let path = std::env::temp_dir().join(format!(
                    "wang-workspace-target-{}-{slot}",
                    std::process::id()
                ));
                match fs::create_dir(&path) {
                    Ok(()) => Some(path),
                    Err(err) if err.kind() == ErrorKind::AlreadyExists => None,
                    Err(err) => panic!("create workspace fixture: {err}"),
                }
            })
            .expect("exclusive workspace fixture");
        let fixture = Self(root);
        fs::create_dir(fixture.0.join("unit")).unwrap();
        for (file, source) in [
            (
                "wang.toml",
                "[package]\nname='entry_probe'\nentry='main.wang'\n",
            ),
            ("main.wang", "fn main() {}"),
            ("chosen.wang", "fn main() { let x = 7; }"),
            ("broken.wang", "fn main() { let yes: bool = 42; }"),
            ("unit/one.test.wang", "@test fn one() {}"),
            ("other.test.wang", "@test fn other() {}"),
        ] {
            fs::write(fixture.0.join(file), source).unwrap();
        }
        fixture
    }

    fn check(&self, path: &str, all: bool) -> Result<(), String> {
        cmd_check(&self.0.join(path), all, None, "text", false)
    }

    fn build(&self, path: &str, all: bool) -> Result<(), String> {
        cmd_build(
            &self.0.join(path),
            "native",
            Some(&self.0.join("probe.wanglib")),
            "lib",
            true,
            all,
            None,
            "text",
        )
    }

    fn list(&self, path: &str, group: &str, all: bool) -> Result<(), String> {
        cmd_test(
            &self.0.join(path),
            None,
            1,
            false,
            all,
            false,
            true,
            TestOptions {
                group: Some(group),
                ..Default::default()
            },
        )
    }

    fn workspace(&self, text: &str) {
        fs::write(self.0.join("wang.project.toml"), text).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for leaf in [
            "wang.project.toml",
            "wang.toml",
            "main.wang",
            "chosen.wang",
            "broken.wang",
            "unit/one.test.wang",
            "other.test.wang",
            "probe.wanglib",
            "probe.pack.json",
        ] {
            let _ = fs::remove_file(self.0.join(leaf));
        }
        let _ = fs::remove_dir(self.0.join("unit"));
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
fn check_keeps_the_requested_file_instead_of_the_default_entry() {
    let f = Fixture::new();
    for all in [false, true] {
        f.check("", all).unwrap();
        assert!(f.check("broken.wang", all).is_err());
    }
    fs::write(f.0.join("main.wang"), "fn main() { let yes: bool = 42; }").unwrap();
    f.check("chosen.wang", true).unwrap();
}

#[test]
fn build_refuses_a_bad_entry_and_packs_only_the_explicit_file() {
    let f = Fixture::new();
    let archive = f.0.join("probe.wanglib");
    assert!(f.build("broken.wang", true).is_err());
    assert!(!archive.try_exists().unwrap());
    assert!(!archive.with_extension("pack.json").try_exists().unwrap());

    f.build("chosen.wang", false).unwrap();
    let normal = fs::read(&archive).unwrap();
    f.build("chosen.wang", true).unwrap();
    assert_eq!(wanglib::open(&archive).unwrap().entry, "chosen.wang");
    assert_eq!(fs::read(&archive).unwrap(), normal);
}

#[test]
fn listing_a_file_or_subtree_does_not_include_an_unrelated_sibling() {
    let f = Fixture::new();
    for path in ["unit", "unit/one.test.wang"] {
        for all in [false, true] {
            f.list(path, "one", all).unwrap();
            assert!(f
                .list(path, "other", all)
                .unwrap_err()
                .contains("unknown test group"));
        }
    }
}

#[test]
fn real_workspace_still_selects_declared_members_for_all_three_commands() {
    let f = Fixture::new();
    f.workspace("[workspace]\nmembers = ['.']\n");
    assert!(f.check("broken.wang", false).is_err());
    f.check("broken.wang", true).unwrap();
    f.build("chosen.wang", true).unwrap();
    assert_eq!(
        wanglib::open(&f.0.join("probe.wanglib")).unwrap().entry,
        "main.wang"
    );
    f.list("unit/one.test.wang", "other", true).unwrap();

    f.workspace("[workspace]\nmembers = []\n");
    f.check("broken.wang", true).unwrap();
}

#[test]
fn malformed_workspace_is_not_treated_as_absent() {
    let f = Fixture::new();
    f.workspace("[workspace\n");
    f.check("chosen.wang", false).unwrap();
    for result in [
        f.check("chosen.wang", true),
        f.build("chosen.wang", true),
        f.list("unit", "one", true),
    ] {
        assert!(result.unwrap_err().contains("wang.project.toml"));
    }
    assert!(!f.0.join("probe.wanglib").try_exists().unwrap());
}
