use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Suite(PathBuf);
impl Suite {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "wang-groups-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let suite = Self(dir);
        for name in ["math", "math2", "build-out", ".wang-tmp"] {
            fs::create_dir(suite.0.join(name)).unwrap();
            fs::write(
                suite.0.join(name).join("add.test.wang"),
                "@Test fn plus() { AssertEq(1 + 2, 3); }\n@Test fn bad() { Assert(false); }\n",
            )
            .unwrap();
        }
        fs::write(
            suite.0.join("math/sub.test.wang"),
            "@Test fn minus() { Assert(true); }\n",
        )
        .unwrap();
        suite
    }

    fn run(&self, args: &[&str], success: bool) -> String {
        let result = Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.status.success(), success, "{args:?}: {text}");
        text
    }
}
impl Drop for Suite {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn group_boundary_filter_empty_and_errors() {
    let s = Suite::new();
    assert_eq!(
        s.run(&["test", ".", "--list-groups"], true)
            .lines()
            .collect::<Vec<_>>(),
        ["math/add", "math/sub", "math2/add"]
    );
    for jobs in ["1", "8"] {
        let out = s.run(
            &[
                "test", ".", "plus", "--group", "math", "--strict", "-j", jobs,
            ],
            true,
        );
        assert!(out.contains("math/add.test.wang::plus ... ok") && out.contains("1 passed"));
        assert!(!out.contains("math2"));
    }
    assert!(s
        .run(&["test", ".", "--group", "math/add", "-q"], false)
        .contains("bad ... FAILED"));
    assert!(s
        .run(&["test", ".", "--group", "mat"], false)
        .contains("unknown test group"));
    for flags in [
        vec!["test", ".", "absent", "--strict"],
        vec!["test", ".", "absent", "--strict", "--native"],
    ] {
        s.run(&flags, false);
    }
}

#[test]
fn directory_changes_are_restored_before_next_case() {
    let s = Suite::new();
    // Single-worker queue runs the last declaration first.
    fs::write(
        s.0.join("change.test.wang"),
        r#"
import os;
import fs;
@Test fn verify() { Assert(fs.exists("math/add.test.wang")); }
@Test fn change() {
    AssertEq(os.cwd(), fs.root());
    os.set_cwd(fs.join(os.cwd(), "math"));
    Assert(os.cwd().EndsWith("math"));
}
"#,
    )
    .unwrap();
    s.run(&["test", "change.test.wang", "--strict", "-j", "1"], true);
}

#[test]
fn format_ignore_is_local_and_explicit_file_still_errors() {
    let s = Suite::new();
    fs::write(s.0.join("math/input.wang"), "fn broken(").unwrap();
    fs::write(s.0.join("math/.wangformatignore"), "input.wang\n").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&s.0, s.0.join("math/loop")).unwrap();
    s.run(&["format", "math"], true);
    s.run(&["format", "math/input.wang", "--check"], false);
    fs::write(s.0.join("math2/input.wang"), "fn broken(").unwrap();
    s.run(&["format", "math2", "--check"], false);
}

#[test]
fn platform_selection_is_explicit_and_strict() {
    let s = Suite::new();
    let path = s.0.join("platform.test.wang");
    let other = if cfg!(windows) { "linux" } else { "windows" };
    fs::write(&path, format!(r#"@Platform("{other}")
@Test fn foreign_case() {{ Assert(false); }}
@Test fn common_case() {{ Assert(true); }}
"#)).unwrap();
    let out = s.run(&["test", "platform.test.wang", "--strict"], true);
    assert!(out.contains("1 passed, 1 skipped"), "{out}");
    s.run(&["test", "platform.test.wang", "foreign_case", "--strict"], false);
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        let out = s.run(&["test", "platform.test.wang", "--native", "--strict"], true);
        assert!(out.contains("1 passed, 0 failed"), "{out}");
        s.run(&["test", "platform.test.wang", "foreign_case", "--native", "--strict"], false);
    }
    for annotation in [r#"@Platform("windwos")"#, "@Platform(1)", r#"@Platform("linux") @Platform("macos")"#] {
        fs::write(&path, format!("{annotation} @Test fn invalid() {{ Assert(true); }}")).unwrap();
        let out = s.run(&["test", "platform.test.wang"], false);
        assert!(out.contains("@Platform"), "{out}");
    }
}

#[test]
#[cfg(all(windows, target_arch = "x86_64"))]
fn native_zero_divisors_fail_only_their_own_cases() {
    let s = Suite::new();
    fs::write(
        s.0.join("zero.test.wang"),
        r#"fn div(x: int, y: int) -> int { return x / y; }
fn rem(x: int, y: int) -> int { return x % y; }
@Test fn a_div_zero() { div(4, 0); }
@Test fn b_rem_zero() { rem(1, 0); }
@Test fn c_still_runs() { AssertEq(rem(10, 3), 1); }
"#,
    )
    .unwrap();
    let out = s.run(&["test", "zero.test.wang", "--native", "--strict", "-v"], false);
    assert!(out.contains("1 passed, 2 failed, 0 unsupported"), "{out}");
    assert_eq!(out.matches("division by zero").count(), 2, "{out}");
    assert!(out.contains("test c_still_runs ... ok"), "{out}");
}

#[test]
#[cfg(all(windows, target_arch = "x86_64"))]
fn native_filter_does_not_run_unselected_failures() {
    if !std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../wang-aot/assets/runtime-types-x64-windows.obj"
    ))
    .exists()
    {
        return;
    }
    let s = Suite::new();
    let out = s.run(
        &[
            "test", ".", "plus", "--group", "math", "--strict", "--native", "-v",
        ],
        true,
    );
    assert!(out.contains("test plus ... ok") && out.contains("1 passed"));
    assert!(!out.contains("test bad"));
    s.run(
        &[
            "test", ".", "bad", "--group", "math", "--strict", "--native",
        ],
        false,
    );
}
