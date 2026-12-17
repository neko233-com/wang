#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[allow(dead_code)]
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use sha2::{Digest, Sha256};
use std::{fs, path::{Path, PathBuf}, time::Duration};
use windows_job::Image;

const ARTIFACTS: &[&str] = &["program.exe", "program.obj", "provider.obj", "wang.pack.json"];
struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        for leaf in ["A", "B", "C", "Failed"] {
            let dir = self.0.join(leaf);
            for file in ARTIFACTS { let _ = fs::remove_file(dir.join(file)); }
            let _ = fs::remove_dir(dir);
        }
        for file in ["wang.toml", "main.wang", "DemoProvider.wang"] {
            let _ = fs::remove_file(self.0.join(file));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn invoke(path: &Path, cwd: &Path, args: &str, expected: i32) -> windows_job::Capture {
    let mut image = Image::new(path);
    image.cwd = Some(cwd);
    image.tail = args;
    let result = image.capture_native_test(Duration::from_secs(20)).expect("owned child");
    assert!(result.issues.is_empty(), "child custody failure: {:?}", result.issues);
    assert_eq!(result.status.and_then(|status| status.code()), Some(expected),
        "child stderr: {:?}", result.stderr);
    result
}

fn receipt(dir: &Path, expected_reuse: bool) -> serde_json::Value {
    let names: std::collections::BTreeSet<_> = fs::read_dir(dir).unwrap()
        .map(|v| v.unwrap().file_name()).collect();
    assert_eq!(names, ARTIFACTS.iter().copied().map(std::ffi::OsString::from).collect());
    let record: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(record["format"], "wang-native-scalar-partition/1");
    assert_eq!(record["relinked"], true);
    let objects = record["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 2);
    assert_eq!(objects[0]["role"], "root");
    assert_eq!(objects[0]["reused"], false);
    assert_eq!(objects[1]["role"], "provider");
    assert_eq!(objects[1]["reused"], expected_reuse);
    for (file, metadata) in [
        ("program.obj", &objects[0]["artifact"]), ("provider.obj", &objects[1]["artifact"]),
        ("program.exe", &record["executable"]),
    ] {
        let bytes = fs::read(dir.join(file)).unwrap();
        assert!(!bytes.is_empty() && bytes.len() <= 16 * 1024 * 1024);
        assert_eq!(metadata["path"], file);
        assert_eq!(metadata["bytes"].as_u64(), Some(bytes.len() as u64));
        assert_eq!(metadata["sha256"].as_str(), Some(format!("{:x}", Sha256::digest(&bytes)).as_str()));
    }
    record
}

#[test]
#[ignore = "requires a separately reviewed candidate with the D08 CLI route admitted and an isolated real Win64 DPAPI profile"]
fn stock_partition_reuses_provider_and_publishes_both_coffs() {
    // Merely setting LOCALAPPDATA does not isolate the actual KnownFolder.
    // Run only in an independently admitted disposable Windows account/VM.
    assert_eq!(std::env::var("WANG_TEST_DISPOSABLE_DPAPI_PROFILE").ok().as_deref(), Some("1"));
    let fixture = Fixture(support::exclusive_temp_dir("native-scalar-partition-cli"));
    let wang = Path::new(env!("CARGO_BIN_EXE_wang"));
    let root = &fixture.0;
    let source = root.join("main.wang");
    let provider = root.join("DemoProvider.wang");
    fs::write(root.join("wang.toml"), "[package]\nname='partition'\nentry='main.wang'\n").unwrap();
    let input = |n: i64| format!("import \"DemoProvider.wang\" as provider; fn main() -> int64 {{ return provider.Answer({n}); }}");
    fs::write(&source, input(37)).unwrap();
    fs::write(&provider, "pub fn Answer(x: int64) -> int64 { return x + 5; }").unwrap();
    let build = |leaf: &str, code| invoke(wang, root,
        &format!("build-bin . --no-plugins --publish-new --module-partition -o {leaf}"), code);

    let start = build("A", 0);
    assert!(start.stderr.is_empty());
    let a = receipt(&root.join("A"), false);
    let original = fs::read(root.join("A/wang.pack.json")).unwrap();
    fs::write(&source, input(38)).unwrap();
    let next = build("B", 0);
    assert!(next.stderr.is_empty());
    let b = receipt(&root.join("B"), true);
    assert_ne!(a["objects"][0]["artifact"]["sha256"], b["objects"][0]["artifact"]["sha256"]);
    assert_eq!(a["objects"][1]["artifact"]["sha256"], b["objects"][1]["artifact"]["sha256"]);
    fs::write(&provider, "pub fn Answer(x: int64) -> int64 { return x + 6; }").unwrap();
    let changed = build("C", 0);
    assert!(changed.stderr.is_empty());
    let c = receipt(&root.join("C"), false);
    assert_ne!(b["objects"][1]["artifact"]["sha256"], c["objects"][1]["artifact"]["sha256"]);
    assert_eq!(build("A", 1).stdout, b"");
    assert_eq!(fs::read(root.join("A/wang.pack.json")).unwrap(), original);
    fs::write(&provider, "broken").unwrap();
    assert!(build("Failed", 1).stdout.is_empty() && !root.join("Failed").exists());
    for (leaf, value) in [("A", 42), ("B", 43), ("C", 44)] {
        let result = invoke(&root.join(leaf).join("program.exe"), &root.join(leaf), "", value);
        assert!(result.stdout.is_empty() && result.stderr.is_empty());
    }
}
