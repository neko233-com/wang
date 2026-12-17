#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[allow(dead_code)]
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use std::{fs, path::{Path, PathBuf}, time::Duration};
use sha2::{Digest, Sha256};

use windows_job::{Capture, Image};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Fixture {
    fn run(&self, executable: &Path, args: &str) -> Capture {
        let mut command = Image::new(executable);
        command.cwd = Some(&self.0);
        command.tail = args;
        let output = command.capture_native_test(Duration::from_secs(25)).expect("owned process");
        assert!(output.issues.is_empty(), "{args}: {:?}", output.issues);
        output
    }

    fn cli(&self, args: &str) -> Capture {
        self.run(Path::new(env!("CARGO_BIN_EXE_wang")), args)
    }
}

#[test]
fn win64_pinned_derive_text_uses_a_checked_selector() {
    let fixture = Fixture(support::exclusive_temp_dir("derive-selector"));
    fs::write(fixture.0.join("wang.toml"),
        "[package]\nname = \"derive-probe\"\nentry = \"main.wang\"\n[modules]\nallow = [\"Io\"]\n").unwrap();
    fs::write(fixture.0.join("main.wang"), r#"
@DeriveText
class Demo {
    Flag: bool;
    Value: int32;
}
fn main() {
    let demo = new Demo { Flag: true, Value: 7 };
    Io.Println(demo.ToString());
}
"#).unwrap();
    let selector = fixture.0.join("select.wang");
    let valid = b"fn Select(isBool: bool) -> bool { return !isBool; }\n";
    fs::write(&selector, valid).unwrap();
    let exact = selector.canonicalize().unwrap();
    let exact = exact.to_str().unwrap().strip_prefix(r"\\?\").unwrap();
    let cli = |digest: &str, output: &str| fixture.cli(&format!(
        "build-bin . --backend native --mode server --no-plugins -o {output} --derive-selector \"{exact}\" --derive-selector-sha256 {digest}",
    ));
    let digest = format!("{:x}", Sha256::digest(valid));
    let denied = fixture.cli("build-bin . --backend native --mode server --no-plugins -o unpinned");
    assert_eq!(denied.status.and_then(|s| s.code()), Some(1));
    assert!(String::from_utf8_lossy(&denied.stderr).contains("E_DERIVE_CONTEXT"));
    assert!(!fixture.0.join("unpinned").exists());
    let wrong = cli(&"0".repeat(64), "wrong");
    assert_eq!(wrong.status.and_then(|s| s.code()), Some(1));
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("SHA-256 does not match"));
    assert!(!fixture.0.join("wrong").exists());
    let built = cli(&digest, "out");
    assert_eq!(built.status.and_then(|s| s.code()), Some(0), "{}", String::from_utf8_lossy(&built.stderr));
    let output = fixture.0.join("out");
    let pack: serde_json::Value = serde_json::from_slice(&fs::read(output.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    let exe = output.join("derive-probe.exe");
    assert_eq!(&fs::read(&exe).unwrap()[..2], b"MZ");
    let run = fixture.run(&exe, "");
    assert_eq!(run.status.and_then(|s| s.code()), Some(0));
    assert!(run.stderr.is_empty());
    assert_eq!(run.stdout, b"Demo(Value=7)\n");
    let invalid = b"fn Select(isBool: bool) -> bool { return Other(isBool); }\n";
    fs::write(&selector, invalid).unwrap();
    let rejected = cli(&format!("{:x}", Sha256::digest(invalid)), "bad-shape");
    assert_eq!(rejected.status.and_then(|s| s.code()), Some(1));
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("expected one Wang fn Select"));
    assert!(!fixture.0.join("bad-shape").exists());
}

#[test]
fn win64_native_static_derives_and_fail_closed_modes() {
    let fixture = Fixture(support::exclusive_temp_dir("win64-static-derives"));
    fs::write(fixture.0.join("wang.toml"),
        "[package]\nname = \"derive-probe\"\nentry = \"main.wang\"\n[modules]\nallow = [\"Io\"]\n").unwrap();
    let path = fixture.0.join("main.wang");
    fs::write(&path, r#"
@Equals
@ToString(type = text)
class Pair {
    Flag: bool;
    Value: int32;
}
@ToString(type = json)
class Counter {
    Flag: bool;
    Total: uint64;
}
@ToString(type = text)
class Manual {
    Comment: string;
    fn ToString() -> string { return self.Comment; }
}
@Default
class Fresh {
    static: bool;
    @Default(value = 7) Number: int32;
}
@Default
class ManualDefault {
    Comment: string;
    static fn Default() -> ManualDefault { return new ManualDefault { Comment: "manual-default" }; }
}
fn main() {
    let one = Fresh.Default();
    let two = Fresh.Default();
    one.Number = 99;
    Io.Println(one.Number);
    Io.Println(two.Number);
    Io.Println(two.static);
    let custom = ManualDefault.Default();
    Io.Println(custom.Comment);
    let first = new Pair { Flag: true, Value: -7 };
    let equal = new Pair { Flag: true, Value: -7 };
    let different = new Pair { Flag: false, Value: -7 };
    let counter = new Counter { Flag: false, Total: 18446744073709551615 };
    let manual = new Manual { Comment: "manual-wins" };
    Io.Println(first.Equals(equal));
    Io.Println(first.Equals(different));
    Io.Println(first.ToString());
    Io.Println(counter.ToString());
    Io.Println(manual.ToString());
}
"#).unwrap();
    let accepted = fixture.cli("check .");
    assert_eq!(accepted.status.and_then(|s| s.code()), Some(0),
        "{}", String::from_utf8_lossy(&accepted.stderr));

    let denied = fixture.cli("build-bin . --backend vm --no-plugins -o decline");
    assert_eq!(denied.status.and_then(|s| s.code()), Some(1));
    assert!(String::from_utf8_lossy(&denied.stderr).contains("E_DERIVE_CONTEXT"));
    assert!(!fixture.0.join("decline").exists());

    let built = fixture.cli("build-bin . --backend native --mode server --no-plugins -o out");
    assert_eq!(built.status.and_then(|s| s.code()), Some(0),
        "{}", String::from_utf8_lossy(&built.stderr));
    let output_dir = fixture.0.join("out");
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(output_dir.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    let exe = output_dir.join("derive-probe.exe");
    let bytes = fs::read(&exe).unwrap();
    assert_eq!(&bytes[..2], b"MZ");
    let run = fixture.run(&exe, "");
    assert_eq!(run.status.and_then(|s| s.code()), Some(0), "{:?}", run.stderr);
    assert!(run.stderr.is_empty());
    let stdout = String::from_utf8(run.stdout).unwrap();
    assert_eq!(stdout, concat!("99\n7\nfalse\nmanual-default\ntrue\nfalse\nPair(Flag=true, Value=-7)\n",
        "{\"Flag\":false,\"Total\":18446744073709551615}\nmanual-wins\n"));

    fs::write(&path, r#"
@ToString(type = yaml)
class Invalid { Flag: bool; }
@Default
class Wrong {
    Flag: bool;
    static fn Default() -> bool { return false; }
}
fn main() {}
"#).unwrap();
    let invalid = fixture.cli("check .");
    assert_eq!(invalid.status.and_then(|s| s.code()), Some(1));
    let stderr = String::from_utf8_lossy(&invalid.stderr);
    assert!(stderr.contains("E_DERIVE_ARGUMENT"));
    assert!(stderr.contains("E_DERIVE_COLLISION"));
}
