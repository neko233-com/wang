#[allow(dead_code)]
mod support;

use serde_json::Value;
use std::fs;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Output};

struct WorkspaceFixture(PathBuf);

impl WorkspaceFixture {
    fn new() -> Self {
        let path = support::exclusive_temp_dir("workspace-test-ownership");
        let fixture = Self(path);
        fixture.write("wang.project.toml", "[workspace]\nmembers = [\"packages/app\"]\n");
        fixture.write("packages/app/wang.toml", r#"
[package]
name = "parent"
entry = "src/main.wang"
[dependencies]
nested = { path = "child" }
[build]
before = "hooks/before.wang"
on_fail = "hooks/fail.wang"
"#);
        fixture.write("packages/app/src/main.wang", "import nested; fn main() -> int32 { return nested.answer() - 7; }");
        fixture.write("packages/app/hooks/before.wang", "fn main() { Io.Println(\"parent-before\"); }");
        fixture.write("packages/app/hooks/fail.wang", "fn main() { Io.Println(\"parent-on-fail\"); }");
        fixture.write("packages/app/child/wang.toml", r#"
[package]
name = "child"
entry = "src/main.wang"
[build]
before = "hooks/before.wang"
"#);
        fixture.write("packages/app/child/src/main.wang", "pub fn answer() -> int32 { return 7; }");
        fixture.write("packages/app/child/hooks/before.wang", "fn main() { Io.Println(\"child-before\"); }");
        fixture.write("packages/app/child/tests/smoke.test.wang",
            "import \"../src/main.wang\" as local; @Test fn child_only() { AssertEq(local.answer(), 7); }");
        fs::create_dir(fixture.0.join("tmp")).unwrap();
        fixture
    }

    fn write(&self, relative: &str, contents: &str) {
        let file = self.0.join(relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_wang"));
        command.current_dir(&self.0)
            .env("WANG_HOME", self.0.join("wang-home"))
            .env("TMP", self.0.join("tmp")).env("TEMP", self.0.join("tmp"))
            .env_remove("WANG_AOT_CC").env_remove("WANG_PLUGIN").env_remove("WANG_PLUGIN_ONCE")
            .args(args);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        command.output().unwrap()
    }
}

impl Drop for WorkspaceFixture {
    fn drop(&mut self) {
        // Remove only the known fixture files. The native runner handles its
        // own successful outputs; preserve unexpected files for inspection.
        for file in [
            "wang.project.toml", "packages/app/wang.toml", "packages/app/src/main.wang",
            "packages/app/hooks/before.wang", "packages/app/hooks/fail.wang",
            "packages/app/child/wang.toml", "packages/app/child/src/main.wang",
            "packages/app/child/hooks/before.wang", "packages/app/child/tests/smoke.test.wang",
            "packages/app/child-extra/tests/smoke.test.wang",
        ] {
            let _ = fs::remove_file(self.0.join(file));
        }
        for dir in [
            "tmp/wang-native-tests", "tmp", "packages/app/child-extra/tests", "packages/app/child-extra",
            "packages/app/child/tests", "packages/app/child/hooks", "packages/app/child/src",
            "packages/app/child", "packages/app/hooks", "packages/app/src", "packages/app", "packages",
        ] {
            let _ = fs::remove_dir(self.0.join(dir));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn stdout(output: &Output) -> &str {
    std::str::from_utf8(&output.stdout).unwrap()
}

fn test_count(output: &str, name: &str) -> usize {
    output.lines().filter(|line| {
        line.starts_with("test ") && line.contains(&format!("{name} ... ok"))
    }).count()
}

fn check_ownership(fixture: &WorkspaceFixture, native: bool, has_parent: bool) {
    let mut args = vec!["test", "--all", "--strict", "-v", "-j", "1"];
    if native {
        args.push("--native");
    }
    let output = fixture.run(&args);
    assert_eq!(output.status.success(), has_parent, "{output:?}");
    let text = stdout(&output);
    let (parent, child) = text.split_once("child-before").unwrap();
    assert!(parent.contains("parent-before"));
    assert_eq!(test_count(parent, "child_only"), 0, "{text}");
    assert_eq!(test_count(parent, "parent_only"), usize::from(has_parent), "{text}");
    assert_eq!(test_count(child, "child_only"), 1, "{text}");
    assert_eq!(test_count(child, "parent_only"), 0, "{text}");
    if has_parent {
        assert!(text.contains("workspace: 2 member(s), 2 ok, 0 failed"), "{text}");
        assert!(!text.contains("parent-on-fail"), "{text}");
    } else {
        let errors = std::str::from_utf8(&output.stderr).unwrap();
        assert!(errors.contains("member parent (") && errors.contains("... failed:"), "{errors}");
        assert!(errors.contains(if native { "incomplete native suite: 0 passed" } else { "no runnable tests selected" }), "{errors}");
        assert!(parent.contains("parent-on-fail"), "{text}");
        assert!(text.contains("workspace: 2 member(s), 1 ok, 1 failed"), "{text}");
    }
}

#[test]
fn nested_workspace_test_files_are_owned_by_their_discovered_member() {
    let fixture = WorkspaceFixture::new();
    let check = fixture.run(&["check", "--all"]);
    assert!(check.status.success() && stdout(&check).contains("workspace: 2 member(s), 2 ok, 0 failed"), "{check:?}");

    let source_file = fixture.run(&["test", "packages/app/child/tests/smoke.test.wang", "--strict"]);
    assert!(source_file.status.success(), "{source_file:?}");
    assert!(stdout(&source_file).contains("child-before"));
    assert_eq!(test_count(stdout(&source_file), "child_only"), 1);
    let directory = fixture.run(&["test", "packages/app", "--strict"]);
    assert!(directory.status.success(), "{directory:?}");
    assert!(stdout(&directory).contains("parent-before"));
    assert_eq!(test_count(stdout(&directory), "child_only"), 1);
    let list = fixture.run(&["test", "packages/app", "--list", "--json"]);
    let list: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(list["format"], "wang-tests/1");
    assert_eq!(list["total"], 1);
    assert_eq!(list["tests"][0]["file"], "child/tests/smoke.test.wang");

    check_ownership(&fixture, false, false);
    #[cfg(all(windows, target_arch = "x86_64"))]
    check_ownership(&fixture, true, false);

    // This ordinary directory shares a prefix with the child member root
    // but is not a workspace member. The parent's test still belongs to it.
    fixture.write("packages/app/child-extra/tests/smoke.test.wang",
        "import nested; @Test fn parent_only() { AssertEq(nested.answer(), 7); }");
    check_ownership(&fixture, false, true);
    #[cfg(all(windows, target_arch = "x86_64"))]
    check_ownership(&fixture, true, true);

    let groups = fixture.run(&["test", "--all", "--list-groups"]);
    assert!(groups.status.success(), "{groups:?}");
    let groups = stdout(&groups);
    assert!(groups.lines().any(|line| line == "child-extra/tests/smoke"), "{groups}");
    assert!(groups.lines().any(|line| line == "tests/smoke"), "{groups}");
    assert!(!groups.lines().any(|line| line == "child/tests/smoke" || line.contains("-before")), "{groups}");

    let filtered = fixture.run(&["test", "packages/app", "child_only", "--all", "--strict"]);
    assert!(!filtered.status.success(), "{filtered:?}");
    assert_eq!(test_count(stdout(&filtered), "child_only"), 1);
    assert_eq!(test_count(stdout(&filtered), "parent_only"), 0);
}
