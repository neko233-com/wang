#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;

use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn hidden(executable: impl AsRef<Path>, cwd: &Path) -> Command {
    let mut cmd = Command::new(executable.as_ref());
    cmd.current_dir(cwd).creation_flags(0x0800_0000).env_remove("WANG_AOT_CC");
    cmd
}

fn wang(dir: &Path, args: &[&str]) -> Output {
    hidden(env!("CARGO_BIN_EXE_wang"), dir).args(args).output().unwrap()
}

#[test]
fn signed_decimal_matches_standalone_cranelift_on_success_and_failure() {
    let owned = Scratch(support::exclusive_temp_dir("signed-decimal"));
    let dir = &owned.0;
    fs::write(
        dir.join("positive.wang"),
        include_str!("../../../tests/checked-signed-decimal.test.wang"),
    ).unwrap();
    fs::write(dir.join("main.wang"), r#"
        import "positive.wang" as good;
        fn main() {
            let args = Os.Args();
            if (args.Len() == 0) {
                good.signed_decimal_boundaries_and_single_evaluation();
                return;
            }
            let cases = ["", "\u{A0}\u{3000}", "+", "-", "12tail", "12\0", "12\u{FEFF}",
                "12\u{200B}", "１２", "1\u{202F}2", "1_000", "0x10", "2147483648",
                "-2147483649", "9223372036854775808", "-9223372036854775809",
                "18446744073709551616", "922337203685477580799999999999999999999999"];
            let text = cases[ParseI32(args[1])];
            if (args[0] == "method32") {
                Io.Println(text.ToInt());
            } else if (args[0] == "method64") {
                Io.Println(text.ToI64());
            } else if (args[0] == "builtin32") {
                Io.Println(ParseI32(text));
            } else {
                Io.Println(ParseI64(text));
            }
            Io.Println("unexpected continuation");
        }
    "#).unwrap();
    let build = wang(dir, &["build", "main.wang", "--no-plugins", "-o", "native"]);
    assert!(build.status.success(), "{build:?}");
    let output = dir.join("native");
    let pack: serde_json::Value = serde_json::from_slice(&fs::read(output.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    let image = output.join(pack["retention"]["image"]["file"].as_str().unwrap());

    let expected = b"-2147483648\n2147483647\n-9223372036854775808\n9223372036854775807\n4\n";
    for result in [wang(dir, &["run", "main.wang"]), hidden(&image, dir).output().unwrap()] {
        assert!(result.status.success(), "{result:?}");
        assert_eq!(result.stdout, expected, "{result:?}");
        assert!(result.stderr.is_empty(), "{result:?}");
    }

    let failures = ["", "\u{a0}\u{3000}", "+", "-", "12tail", "12\0", "12\u{feff}",
        "12\u{200b}", "１２", "1\u{202f}2", "1_000", "0x10", "2147483648", "-2147483649",
        "9223372036854775808", "-9223372036854775809", "18446744073709551616",
        "922337203685477580799999999999999999999999"];
    for (route, width) in [("method32", "i32"), ("method64", "i64"),
        ("builtin32", "i32"), ("builtin64", "i64")] {
        for (i, raw) in failures.iter().enumerate() {
            if width == "i64" && matches!(i, 12 | 13) {
                continue; // outside i32 but valid i64
            }
            let case = i.to_string();
            let expected = format!("cannot parse `{raw}` as {width}");
            let vm = wang(dir, &["run", "main.wang", "--", route, &case]);
            let pe = hidden(&image, dir).args([route, &case]).output().unwrap();
            for bad in [vm, pe] {
                assert_eq!(bad.status.code(), Some(1), "{route} input {raw:?}: {bad:?}");
                assert!(bad.stdout.is_empty(), "{route} input {raw:?}: {bad:?}");
                assert!(String::from_utf8_lossy(&bad.stderr).contains(&expected),
                    "{route} input {raw:?}: {bad:?}");
            }
        }
    }

    fs::write(dir.join("worker.wang"), r#"
        fn worker() { let value = ParseI32("1"); }
        fn main() { Task.LaunchFallible(worker); }
    "#).unwrap();
    let rejected = wang(dir, &["check", "worker.wang", "--json"]);
    assert!(!rejected.status.success(), "{rejected:?}");
    assert!(String::from_utf8_lossy(&rejected.stdout).contains("E_TASK_FAILURE_UNPROVEN"), "{rejected:?}");
}
