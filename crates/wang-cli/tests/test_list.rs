use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Suite(PathBuf);

impl Suite {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "wang-list-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let suite = Self(path);
        fs::create_dir(suite.0.join("unit")).unwrap();
        suite
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(&self.0)
            .arg("test")
            .args(args)
            .output()
            .unwrap()
    }

    fn list(&self, args: &[&str], ok: bool) -> Value {
        let result = self.run(args);
        assert_eq!(result.status.success(), ok, "{args:?} {result:?}");
        assert!(result.stderr.is_empty(), "{result:?}");
        let doc: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(doc["format"], "wang-tests/1");
        assert_eq!(doc["ok"], ok);
        assert_eq!(doc["diagnostics"].as_array().unwrap().is_empty(), ok);
        if !ok {
            assert_eq!(doc["tests"], json!([]));
        }
        doc
    }
}

impl Drop for Suite {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn checked_list_is_deterministic_and_does_not_execute_hooks_initializers_or_cases() {
    let suite = Suite::new();
    suite.write(
        "wang.toml",
        r#"
[package]
name = "inventory"
version = "0.1.0"
entry = "unit/a.test.wang"
[build]
before = "hook.wang"
after = "hook.wang"
on_fail = "hook.wang"
[modules.profiles.local]
deny = ["Net"]
"#,
    );
    suite.write("hook.wang", r#"fn main() { Panic("hook ran"); }"#);
    let other = if cfg!(windows) { "linux" } else { "windows" };
    suite.write(
        "unit/a.test.wang",
        &format!(
            r#"
        fn bomb() -> int {{ Panic("initializer ran"); return 7; }}
        var startup: int = bomb();
        @Test fn z_case() {{ Panic("test ran"); }}
        @skip @test fn b_skip() {{}}
        @platform("{other}") @test fn a_foreign() {{}}
        @test fn with_argument(x: int) {{}}
        @Ignore @test fn c_ignore() {{}}
        fn main() {{ Panic("main ran"); }}
    "#
        ),
    );
    suite.write("unit/b.test.wang", "@test fn z_case() {}");
    fs::create_dir(suite.0.join("build-no")).unwrap();
    suite.write("build-no/broken.test.wang", "not valid wang");
    let args = [".", "--list", "--json", "--profile", "local"];
    let doc = suite.list(&args, true);
    assert_eq!(doc, suite.list(&["--list"], true));
    assert_eq!(doc["host"], std::env::consts::OS);
    assert_eq!(doc["files"], 2);
    assert_eq!(doc["total"], 5);
    assert_eq!(doc["runnable"], 2);
    assert_eq!(doc["skipped"], 3);
    let cases = &doc["tests"];
    assert_eq!(cases[0]["file"], "unit/a.test.wang");
    assert_eq!(cases[0]["group"], "unit/a");
    assert_eq!(cases[0]["function"], "a_foreign");
    assert_eq!(cases[0]["platform"], other);
    assert_eq!(cases[0]["skip_reason"], "platform");
    assert_eq!(cases[1]["skip_reason"], "skip");
    assert_eq!(cases[2]["skip_reason"], "ignore");
    assert!(cases[3]["skip_reason"].is_null());
    assert_eq!(cases[4]["file"], "unit/b.test.wang");
    assert_eq!(doc["excluded"][0]["function"], "with_argument");
    assert!(!suite.run(&[".", "--strict"]).status.success());
}

#[test]
fn single_file_filters_and_malformed_inputs() {
    let suite = Suite::new();
    suite.write(
        "unit/a.test.wang",
        "@test fn accept() {} @test fn reject() {}",
    );
    suite.write("unit/b.test.wang", "@test fn invalid() { missing(); }");
    suite.write("single.wang", "@test fn legacy() {}");
    let doc = suite.list(&[".", "acc", "--list", "--json", "--group", "unit/a"], true);
    assert_eq!(doc["total"], 1);
    assert_eq!(doc["tests"][0]["function"], "accept");
    let doc = suite.list(&["single.wang", "--list", "--json"], true);
    assert_eq!(doc["tests"][0]["file"], "single.wang");
    let doc = suite.list(&["single.wang", "none", "--list"], true);
    assert_eq!(doc["total"], 0);
    suite.list(&[".", "--list", "--json"], false);
    suite.list(&[".", "--list", "--group", "missing"], false);
    suite.list(&["single.wang", "--list", "--profile", "missing"], false);
    suite.write("single.wang", r#"@platform("nowhere") @test fn bad() {}"#);
    suite.list(&["single.wang", "--list", "--json"], false);
}

#[test]
fn conflicting_run_flags_are_rejected_before_execution() {
    let suite = Suite::new();
    suite.write("unit/a.test.wang", "@test fn run() { Panic(\"ran\"); }");
    for opt in [
        "--strict",
        "--native",
        "--all",
        "--list-groups",
        "-q",
        "-v",
        "--jobs=1",
    ] {
        let out = suite.run(&[".", "--list", "--json", opt]);
        assert_eq!(out.status.code(), Some(2), "{opt}: {out:?}");
        assert!(out.stdout.is_empty());
    }
    assert_eq!(suite.run(&["--json"]).status.code(), Some(2));
}
