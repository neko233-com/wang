#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;

#[path = "support/fixture_process.rs"]
mod fixture_process;

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(exe: impl AsRef<Path>, cwd: &Path, args: &[&str]) -> Output {
    fixture_process::run(
        Command::new(exe.as_ref())
            .current_dir(cwd)
            .env_remove("WANG_AOT_CC")
            .env_remove("WANG_AOT_MEMSTATS")
            .args(args),
    )
}

#[test]
fn standalone_first_trap_stops_before_later_argument_or_callee() {
    // A negative *standalone* fixture, not an always-failing Wang @Test
    // file; it deliberately does not assert legacy native harness behavior.
    let scratch = Scratch(support::exclusive_temp_dir("native-first-failure"));
    let dir = &scratch.0;
    fs::write(
        dir.join("main.wang"),
        r#"
        fn zero() -> int32 { Io.Println(2); return 0; }
        fn first() -> int32 { Io.Println(1); return 8 / zero(); }
        fn later() -> int32 { Io.Println(3); Panic("late argument"); return 4; }
        fn combine(a: int32, b: int32) -> int32 { Io.Println(4); return a + b; }
        fn main() { Io.Println(combine(first(), later())); Io.Println(5); }
    "#,
    )
    .unwrap();

    let cli = env!("CARGO_BIN_EXE_wang");
    let vm = run(cli, dir, &["run", "main.wang"]);
    assert_eq!(vm.status.code(), Some(1), "{vm:?}");
    assert_eq!(vm.stdout, b"1\n2\n");
    let diagnostic = std::str::from_utf8(&vm.stderr).unwrap();
    assert_eq!(
        diagnostic.matches("division by zero").count(),
        1,
        "{diagnostic}"
    );
    assert!(!diagnostic.contains("late argument"), "{diagnostic}");

    let build = run(
        cli,
        dir,
        &["build", "main.wang", "--no-plugins", "-o", "native"],
    );
    assert!(build.status.success(), "{build:?}");
    let out = dir.join("native");
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    let image = out.join(pack["retention"]["image"]["file"].as_str().unwrap());
    let bytes = fs::read(&image).unwrap();
    assert_eq!(&bytes[..2], b"MZ");
    let pe = u32::from_le_bytes(bytes[0x3c..0x40].try_into().unwrap()) as usize;
    assert_eq!(&bytes[pe..pe + 6], b"PE\0\0\x64\x86");
    let native = run(&image, dir, &[]);
    assert_eq!(native.status.code(), Some(1), "{native:?}");
    assert_eq!(native.stdout, vm.stdout);
    assert_eq!(native.stderr, b"wang: division by zero\n");
}

fn failed_suite(dir: &Path, source: &str) -> (Output, Output) {
    fs::write(dir.join("cases.test.wang"), source).unwrap();
    let execute = |native: bool| {
        let mut cli = Command::new(env!("CARGO_BIN_EXE_wang"));
        cli.current_dir(dir)
            .env_remove("WANG_AOT_CC")
            .env_remove("WANG_AOT_MEMSTATS")
            // The CLI intentionally keeps failed artifacts. Own them here.
            .env("TMP", dir)
            .env("TEMP", dir)
            .args(["test", "cases.test.wang", "--strict", "-v", "-j", "1"]);
        if native {
            cli.arg("--native");
        }
        let output = fixture_process::run(&mut cli);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(
            !String::from_utf8_lossy(&output.stdout).contains("forbidden-"),
            "{output:?}"
        );
        output
    };
    (execute(false), execute(true))
}

#[test]
fn native_result_boundary_preserves_output_and_reports_success_and_failure() {
    let dir = Scratch(support::exclusive_temp_dir("native-result-boundary"));
    let (vm, native) = failed_suite(
        &dir.0,
        r#"
@Test fn a_partial() { Io.Print("step "); Io.Print(1); }
@Test fn b_lines() { Io.Println("line"); Io.Println(""); }
@Test fn c_failure() { Io.Print("unfinished"); Panic("intentional case failure"); }
@Test fn d_recovery() {}
"#,
    );
    let report = String::from_utf8(native.stdout).unwrap();
    let expected = concat!(
        "step 1\ntest a_partial ... ok\n",
        "line\n\ntest b_lines ... ok\n",
        "unfinished\ntest c_failure ... FAILED\n",
        "test d_recovery ... ok\n",
        "native: 3 passed, 1 failed, 0 unsupported, 1 file(s)\n",
    );
    assert!(report.ends_with(expected), "{report:?}");
    assert!(!report.contains('\x1e'));
    assert!(String::from_utf8_lossy(&native.stderr).contains("intentional case failure"));
    assert!(String::from_utf8_lossy(&vm.stdout).contains("3 passed, 0 skipped, 1 failed, 4 total"));

    // With just the unterminated pass, the CLI must agree with the native
    // image's zero exit status, including when output is suppressed.
    let ok = fixture_process::run(
        Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(&dir.0)
            .env_remove("WANG_AOT_CC")
            .env_remove("WANG_AOT_MEMSTATS")
            .env("TMP", &dir.0)
            .env("TEMP", &dir.0)
            .args([
                "test",
                "cases.test.wang",
                "a_partial",
                "--native",
                "--strict",
                "-q",
                "-j",
                "1",
            ]),
    );
    assert!(ok.status.success(), "{ok:?}");
    assert_eq!(
        ok.stdout,
        b"native: 1 passed, 0 failed, 0 unsupported, 1 file(s)\n"
    );
}

#[test]
fn synchronous_cases_stop_at_the_first_cause_and_recover_in_one_native_file() {
    let dir = Scratch(support::exclusive_temp_dir("native-case-failure"));
    let (vm, native) = failed_suite(
        &dir.0,
        r#"
fn zero() -> int32 { Io.Println("zero-entered"); return 0; }
fn divide() -> int32 { return 8 / zero(); }
fn later() -> int32 { Io.Println("forbidden-argument"); Panic("late panic"); return 4; }
fn combine(a: int32, b: int32) -> int32 { Io.Println("forbidden-call"); return a + b; }
fn nested(value: int32) -> int32 {
    if (value > 0) { return nested(value - 1); }
    Assert(false);
    Io.Println("forbidden-helper");
    return 99;
}
@Test fn a_division() {
    Io.Println(combine(divide(), later()));
    Io.Println("forbidden-divide");
}
@Test fn b_assert() {
    Io.Println(nested(3));
    Io.Println("forbidden-assert");
}
@Test fn c_panic() {
    Panic("first panic");
    Panic("later panic");
}
@Test fn d_read() {
    let list: [int32] = [1, 2, 3];
    Io.Println(list[7]);
    Io.Println("forbidden-read");
}
@Test fn e_write() {
    let list: [int32] = [1, 2, 3];
    list[7] = 2;
    Io.Println("forbidden-write");
}
@Test fn z_recovery() {
    AssertEq(combine_ok(3), 6);
    Io.Println("case-recovered");
}
fn combine_ok(x: int32) -> int32 { return x + x; }
fn cb(x: int) -> bool {
    if (x == 1) { Io.Println("cb-one"); Panic("predicate panic"); }
    Io.Println("forbidden-callback");
    return true;
}
@Test fn f_query() {
    let xs: List<int> = List.New();
    xs.Push(1);
    xs.Push(2);
    Io.Println(xs.First(cb));
    Io.Println("forbidden-query");
}
struct Point { x: int32; }
fn change_row(index: int) {
    var rows: [Point; 2] = [new Point { x: 4 }, new Point { x: 5 }];
    rows[index] = new Point { x: 6 };
    Io.Println("forbidden-packed");
}
@Test fn g_packed() {
    change_row(2);
    Io.Println("forbidden-packed-caller");
}
@Test fn h_compound() {
    var x: int32 = 45;
    x /= zero();
    Io.Println("forbidden-compound");
}
@Test fn i_short() {
    Assert(false && divide() > 0 || true);
}
"#,
    );
    let vm_log = String::from_utf8(vm.stdout).unwrap();
    let native_log = String::from_utf8(native.stdout).unwrap();
    for log in [&vm_log, &native_log] {
        for case in [
            "a_division",
            "b_assert",
            "c_panic",
            "d_read",
            "e_write",
            "f_query",
            "g_packed",
            "h_compound",
        ] {
            assert_eq!(
                log.matches(&format!("test {case} ... FAILED")).count(),
                1,
                "{log}"
            );
        }
        for case in ["i_short", "z_recovery"] {
            assert_eq!(
                log.matches(&format!("test {case} ... ok")).count(),
                1,
                "{log}"
            );
        }
        assert_eq!(log.matches("zero-entered").count(), 2, "{log}");
        assert_eq!(log.matches("cb-one").count(), 1, "{log}");
        assert_eq!(log.matches("case-recovered").count(), 1, "{log}");
    }
    assert!(
        vm_log.contains("2 passed, 0 skipped, 8 failed, 10 total"),
        "{vm_log}"
    );
    assert!(
        native_log.contains("2 passed, 8 failed, 0 unsupported, 1 file(s)"),
        "{native_log}"
    );
    assert!(
        native_log.find("test h_compound ... FAILED").unwrap()
            < native_log.find("case-recovered").unwrap()
    );
    let diagnostics = String::from_utf8(native.stderr).unwrap();
    assert_eq!(
        diagnostics.lines().take(8).collect::<Vec<_>>(),
        [
            "division by zero",
            "assertion failed",
            "first panic",
            "get index out of bounds",
            "set index out of bounds",
            "predicate panic",
            "packed record array index out of bounds",
            "division by zero",
        ],
        "{diagnostics}"
    );
    assert!(
        !diagnostics.contains("late panic") && !diagnostics.contains("later panic"),
        "{diagnostics}"
    );
    let vm_diag = String::from_utf8(vm.stderr).unwrap();
    assert_eq!(
        vm_diag.matches("runtime error: division by zero").count(),
        2,
        "{vm_diag}"
    );
    assert!(
        !vm_diag.contains("late panic") && !vm_diag.contains("later panic"),
        "{vm_diag}"
    );
}

#[test]
fn failed_initializer_skips_the_body_and_reports_every_selected_case() {
    let dir = Scratch(support::exclusive_temp_dir("native-case-init"));
    let (vm, native) = failed_suite(
        &dir.0,
        r#"
let initial: int = fail_setup();
let tail: int = forbidden();
fn fail_setup() -> int {
    Io.Println("entered-initializer");
    Panic("initializer panic");
    return 8;
}
fn forbidden() -> int {
    Io.Println("forbidden-initializer");
    return 1;
}
@Test fn a_body() { Io.Println("forbidden-a"); }
@Test fn b_body() { Io.Println("forbidden-b"); }
"#,
    );
    for out in [vm, native] {
        let log = String::from_utf8(out.stdout).unwrap();
        let diagnostics = String::from_utf8(out.stderr).unwrap();
        assert_eq!(log.matches("entered-initializer").count(), 2, "{log}");
        for case in ["a_body", "b_body"] {
            assert_eq!(
                log.matches(&format!("test {case} ... FAILED")).count(),
                1,
                "{log}"
            );
        }
        assert_eq!(
            diagnostics
                .lines()
                .filter(|line| line.ends_with("initializer panic"))
                .count(),
            2,
            "{diagnostics}"
        );
    }
}
