//! Ordinary Win64 Console publication and detached GUI generation rollback.
#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use object::{Architecture, BinaryFormat, Object};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs};
use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};

const MANIFEST: &str = "[package]\nname='terrain-release'\nversion='1.0.0'\nentry='main.wang'\n";
const V1: &str = "fn main() { Io.Println(\"terrain generation 31\"); }\n";
const V2: &str = "fn main() { Io.Println(\"terrain generation 53\"); }\n";
const PRODUCT: [&str; 3] = ["terrain-release.exe", "terrain-release.obj", "wang.pack.json"];

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("owned generation fixture retained at {}", self.0.display());
            return;
        }
        let Ok(temp) = env::temp_dir().canonicalize() else { return };
        if !self.0.canonicalize().is_ok_and(|p| p.parent() == Some(temp.as_path())) { return; }
        for generation in ["release-v1", "release-v2"] {
            let dir = self.0.join(generation);
            for leaf in PRODUCT { let _ = fs::remove_file(dir.join(leaf)); }
            let _ = fs::remove_dir(dir);
        }
        for home in [
            "home-first", "home-occupied", "home-second", "home-direct-file",
            "home-broken", "home-launch-a", "home-launch-b", "home-relaunch-a",
        ] {
            let _ = fs::remove_dir(self.0.join(home));
        }
        for leaf in ["wang.toml", "main.wang"] { let _ = fs::remove_file(self.0.join(leaf)); }
        let _ = fs::remove_dir(&self.0);
    }
}

impl Fixture {
    fn environment(&self, tag: &str) -> Vec<u16> {
        let home = self.0.join(format!("home-{tag}"));
        fs::create_dir(&home).unwrap();
        let system = PathBuf::from(env::var_os("SystemRoot").unwrap());
        let mut vars = BTreeMap::<&str, OsString>::new();
        for key in ["HOME", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "TEMP", "TMP", "WANG_HOME"] {
            vars.insert(key, home.clone().into());
        }
        vars.insert("PATH", system.join("System32").into());
        vars.insert("SYSTEMROOT", system.clone().into());
        vars.insert("WINDIR", system.into());
        vars.insert("GIT_ALLOW_PROTOCOL", "none".into());
        let mut environment = Vec::new();
        for (key, value) in vars {
            environment.extend(key.encode_utf16());
            environment.push('=' as u16);
            environment.extend(value.encode_wide());
            environment.push(0);
        }
        environment.push(0);
        environment
    }

    fn publish(&self, tag: &str, args: &str, exit: i32) -> windows_job::Capture {
        let environment = self.environment(tag);
        let mut image = windows_job::Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
        image.cwd = Some(&self.0);
        image.tail = args;
        image.environment = Some(&environment);
        let capture = image.capture(Some(Duration::from_secs(20))).unwrap();
        let stderr = String::from_utf8_lossy(&capture.stderr);
        assert!(capture.issues.is_empty(), "{tag}: {:?} {stderr}", capture.issues);
        assert_eq!(capture.status.as_ref().and_then(|s| s.code()), Some(exit), "{tag}: {stderr}");
        capture
    }

    fn run_app(&self, tag: &str, generation: &Path, stdout: &[u8]) {
        let environment = self.environment(tag);
        let executable = generation.join(PRODUCT[0]);
        let mut image = windows_job::Image::new(&executable);
        // No source or application siblings are sought in the workspace.
        // The existing detached Windows Job sets exact inherited stdio and
        // treats forced exit, missing EOF, or a nonempty Job as capture issues.
        image.cwd = Some(generation);
        image.environment = Some(&environment);
        let capture = image.capture(Some(Duration::from_secs(5))).unwrap();
        assert!(capture.issues.is_empty(), "{tag}: {:?}", capture.issues);
        assert_eq!(capture.status.and_then(|s| s.code()), Some(0), "{tag}");
        assert_eq!(capture.stdout, stdout, "{tag}");
        assert!(capture.stderr.is_empty(), "{tag}: {:?}", capture.stderr);
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Generation {
    image: Vec<u8>,
    object: Vec<u8>,
    pack: Vec<u8>,
    files: [(u32, u32, u32); 3],
}

impl Generation {
    fn read(path: &Path) -> Self {
        let observed: BTreeSet<_> = fs::read_dir(path).unwrap()
            .map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(observed, BTreeSet::from(PRODUCT.map(OsString::from)));
        let [(image_id, image), (object_id, object), (pack_id, pack)] = PRODUCT.map(|name| {
            const LIMIT: u64 = 2 * 1024 * 1024;
            let file = fs::File::open(path.join(name)).unwrap();
            let len = file.metadata().unwrap().len();
            assert!((1..=LIMIT).contains(&len));
            // SAFETY: Win32 fills the POD using the live File's borrowed handle.
            let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
            assert_ne!(unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) }, 0);
            assert_ne!((info.nFileIndexHigh, info.nFileIndexLow), (0, 0));
            let id = (info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow);
            let mut bytes = Vec::with_capacity(len as usize);
            file.take(LIMIT + 1).read_to_end(&mut bytes).unwrap();
            assert_eq!(bytes.len() as u64, len);
            (id, bytes)
        });
        Self { image, object, pack, files: [image_id, object_id, pack_id] }
    }

    fn validate(&self, mode: &str, marker: &[u8], other: &[u8]) {
        assert!(self.image.len() > 128 && &self.image[..2] == b"MZ");
        let pe = u32::from_le_bytes(self.image[60..64].try_into().unwrap()) as usize;
        assert!(pe >= 64 && pe <= self.image.len() - 26);
        assert_eq!(&self.image[pe..pe + 6], b"PE\0\0\x64\x86");
        assert_eq!(&self.image[pe + 24..pe + 26], b"\x0b\x02");
        let parsed = object::read::pe::PeFile64::parse(&self.image[..]).unwrap();
        assert_eq!(parsed.architecture(), Architecture::X86_64);
        assert_eq!(parsed.kind(), object::ObjectKind::Executable);
        assert_ne!(parsed.entry(), 0);
        let subsystem = if mode == "app" { object::pe::IMAGE_SUBSYSTEM_WINDOWS_GUI }
            else { object::pe::IMAGE_SUBSYSTEM_WINDOWS_CUI };
        assert_eq!(parsed.nt_headers().optional_header.subsystem.get(object::LittleEndian), subsystem);
        let obj = object::File::parse(self.object.as_slice()).unwrap();
        assert_eq!(obj.format(), BinaryFormat::Coff);
        assert_eq!(obj.architecture(), Architecture::X86_64);
        for bytes in [&self.image, &self.object] {
            assert!(bytes.windows(marker.len()).any(|window| window == marker));
            assert!(!bytes.windows(other.len()).any(|window| window == other));
        }
        let report: Value = serde_json::from_slice(&self.pack).unwrap();
        assert_eq!(report["format"], "wang-pack/1");
        assert_eq!(report["package"], "terrain-release");
        assert_eq!(report["source_files"], 1);
        assert_eq!(report["mode"], mode);
        assert_eq!(report["target"], "bin-aot");
        let retained = &report["retention"];
        assert_eq!(retained["triple"], "x86_64-pc-windows-msvc");
        assert_eq!(retained["plugins"], false);
        assert_eq!(retained["image"]["appended_bytes"], 0);
        assert_eq!(retained["image"]["file"], PRODUCT[0]);
        assert_eq!(retained["object"]["file"], PRODUCT[1]);
        assert_eq!(retained["image"]["bytes"], self.image.len());
        assert_eq!(retained["object"]["bytes"], self.object.len());
    }

    fn check_artifact_digests(&self, marker: &[u8], other: &[u8]) {
        assert_eq!(marker.len(), other.len());
        let report: Value = serde_json::from_slice(&self.pack).unwrap();
        for (role, bytes) in [("image", &self.image), ("object", &self.object)] {
            let recorded = report["retention"][role]["sha256"].as_str().unwrap();
            assert_eq!(recorded, format!("{:x}", Sha256::digest(bytes)));
            let start = bytes.windows(marker.len()).position(|part| part == marker).unwrap();

            // Model a same-size artifact mix-up in memory, never by changing
            // a published generation or launching a modified artifact.
            let mut mixed = Sha256::new();
            mixed.update(&bytes[..start]);
            mixed.update(other);
            mixed.update(&bytes[start + marker.len()..]);
            assert_ne!(recorded, format!("{:x}", mixed.finalize()));
        }
    }
}

#[test]
fn native_publish_new_generations_are_complete_and_never_replace_the_previous_release() {
    let f = Fixture(support::exclusive_temp_dir("native-release"));
    let old = f.0.join("release-v1");
    let new = f.0.join("release-v2");
    fs::write(f.0.join("wang.toml"), MANIFEST).unwrap();
    fs::write(f.0.join("main.wang"), V1).unwrap();

    let first = f.publish("first", "build-bin . --publish-new --no-plugins -o release-v1", 0);
    assert!(first.stderr.is_empty());
    assert!(String::from_utf8(first.stdout).unwrap().trim_end().ends_with("release-v1"));
    let observed = Generation::read(&old);
    observed.validate("server", b"terrain generation 31", b"terrain generation 53");
    observed.check_artifact_digests(b"terrain generation 31", b"terrain generation 53");

    fs::write(f.0.join("main.wang"), V2).unwrap();
    let occupied = f.publish("occupied", "build-bin . --publish-new --no-plugins -o release-v1", 1);
    assert!(occupied.stdout.is_empty());
    assert!(String::from_utf8(occupied.stderr).unwrap().contains("E_NATIVE_PUBLISH_OCCUPIED"));
    assert_eq!(Generation::read(&old), observed);
    assert!(!new.exists());

    let second = f.publish("second", "build-bin . --publish-new --no-plugins -o release-v2", 0);
    assert!(second.stderr.is_empty());
    assert!(String::from_utf8(second.stdout).unwrap().trim_end().ends_with("release-v2"));
    let updated = Generation::read(&new);
    updated.validate("server", b"terrain generation 53", b"terrain generation 31");
    updated.check_artifact_digests(b"terrain generation 53", b"terrain generation 31");
    assert_ne!(updated.image, observed.image);
    assert_ne!(updated.object, observed.object);
    assert_eq!(Generation::read(&old), observed);
    assert!(!fs::read_dir(&f.0).unwrap().any(|entry| {
        entry.unwrap().file_name().to_string_lossy().starts_with(".wang-release-stage-")
    }));
    assert!(["home-first", "home-occupied", "home-second"].into_iter()
        .all(|leaf| fs::read_dir(f.0.join(OsStr::new(leaf))).unwrap().next().is_none()));
}

#[test]
fn native_publish_new_app_generations_are_gui_and_can_relaunch_the_original() {
    let f = Fixture(support::exclusive_temp_dir("native-app-release"));
    let old = f.0.join("release-v1");
    let new = f.0.join("release-v2");
    let source = f.0.join("main.wang");
    fs::write(f.0.join("wang.toml"), MANIFEST).unwrap();
    fs::write(&source, V1).unwrap();

    let denied = f.publish("direct-file", "build-bin main.wang --mode app --publish-new --no-plugins -o release-v1", 1);
    assert!(denied.stdout.is_empty());
    assert!(String::from_utf8(denied.stderr).unwrap().contains("E_NATIVE_PUBLISH_OPTIONS"));
    assert!(!old.exists());

    let first = f.publish("first", "build-bin . --mode app --publish-new --no-plugins -o release-v1", 0);
    assert!(first.stderr.is_empty());
    assert!(String::from_utf8(first.stdout).unwrap().trim_end().ends_with("release-v1"));
    let observed = Generation::read(&old);
    observed.validate("app", b"terrain generation 31", b"terrain generation 53");
    f.run_app("launch-a", &old, b"terrain generation 31\n");

    fs::write(&source, "fn main( {\n").unwrap();
    let broken = f.publish("broken", "build-bin . --mode app --publish-new --no-plugins -o release-v2", 1);
    assert!(broken.stdout.is_empty() && !broken.stderr.is_empty());
    assert!(!new.exists());
    assert_eq!(Generation::read(&old), observed);

    fs::write(&source, V2).unwrap();
    let occupied = f.publish("occupied", "build-bin . --mode app --publish-new --no-plugins -o release-v1", 1);
    assert!(occupied.stdout.is_empty());
    assert!(String::from_utf8(occupied.stderr).unwrap().contains("E_NATIVE_PUBLISH_OCCUPIED"));
    assert_eq!(Generation::read(&old), observed);
    assert!(!new.exists());

    let second = f.publish("second", "build-bin . --mode app --publish-new --no-plugins -o release-v2", 0);
    assert!(second.stderr.is_empty());
    assert!(String::from_utf8(second.stdout).unwrap().trim_end().ends_with("release-v2"));
    let updated = Generation::read(&new);
    updated.validate("app", b"terrain generation 53", b"terrain generation 31");
    assert_ne!(updated.image, observed.image);
    assert_ne!(updated.object, observed.object);
    f.run_app("launch-b", &new, b"terrain generation 53\n");
    f.run_app("relaunch-a", &old, b"terrain generation 31\n");
    assert_eq!(Generation::read(&old), observed);
    assert_eq!(Generation::read(&new), updated);
    assert!(!fs::read_dir(&f.0).unwrap().any(|entry| {
        entry.unwrap().file_name().to_string_lossy().starts_with(".wang-release-stage-")
    }));
}

#[test]
fn stock_release_fence_keeps_three_file_publish_and_refuses_unqualified_routes() {
    let f = Fixture(support::exclusive_temp_dir("stock-release-fence"));
    let root = &f.0;
    let environment = f.environment("first");
    let cli = Path::new(env!("CARGO_BIN_EXE_wang"));
    let invoke = |executable: &Path, cwd: &Path, tail: &str, code: i32| {
        let mut image = windows_job::Image::new(executable);
        image.cwd = Some(cwd);
        image.tail = tail;
        image.environment = Some(&environment);
        let out = image.capture_native_test(Duration::from_secs(20)).unwrap();
        assert!(out.issues.is_empty(), "{tail}: {:?}", out.issues);
        assert_eq!(out.status.and_then(|s| s.code()), Some(code),
            "{tail}: {}", String::from_utf8_lossy(&out.stderr));
        out
    };

    for (tail, expected, absent) in [
        ("build-bin --help", &["--publish-new", "--derive-selector"][..], "--module-partition"),
        ("module --help", &["setup", "import", "trust", "export-range"][..], "plan-enable"),
        ("module trust approve --help", &["approve"][..], "plan-enable"),
        ("--help", &["bytemsg233"][..], "plan-enable"),
    ] {
        let out = invoke(cli, root, tail, 0);
        let help = String::from_utf8(out.stdout).unwrap();
        for word in expected { assert!(help.contains(*word), "{tail}: missing {word}"); }
        assert!(!help.contains(absent), "{tail}: unexpected {absent}");
    }

    // No valid project yet. Stock parsing must refuse the routes before it
    // reaches package discovery, DPAPI, project locks or account policy.
    let out = invoke(cli, root, "build-bin . --no-plugins --publish-new --module-partition -o blocked", 2);
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--module-partition"));
    assert!(!root.join("blocked").exists());
    let out = invoke(cli, root, "module plan-enable missing-project --alias test", 2);
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("plan-enable"));
    assert!(!root.join("missing-project").exists());
    assert!(!root.join("wang.lock").exists());

    fs::write(root.join("wang.toml"), MANIFEST).unwrap();
    fs::write(root.join("main.wang"), V1).unwrap();
    let out = invoke(cli, root, "build-bin . --publish-new --no-plugins -o release-v1", 0);
    assert!(out.stderr.is_empty());
    assert!(String::from_utf8_lossy(&out.stdout).trim_end().ends_with("release-v1"));
    let generation = root.join("release-v1");
    Generation::read(&generation).validate("server", b"terrain generation 31", b"terrain generation 53");
    let out = invoke(&generation.join(PRODUCT[0]), &generation, "", 0);
    assert_eq!(out.stdout, b"terrain generation 31\n");
    assert!(out.stderr.is_empty());
    assert!(!root.join("wang.lock").exists());
    assert!(!fs::read_dir(root).unwrap().any(|entry| {
        entry.unwrap().file_name().to_string_lossy().starts_with(".wang-release-stage-")
    }));
    assert!(fs::read_dir(root.join("home-first")).unwrap().next().is_none());
}

#[test]
fn contextual_decimal_literals_round_once_in_vm_and_win64() {
    const SOURCE: &str = r#"
fn main() {
    let above: float32 = 1.0000000596046448;
    let below: float32 = 1.0000000596046447;
    let tie: float32 = 1.000000059604644775390625;
    let negative: float32 = -1.0000000596046448;
    let wide: float64 = 1.0000000596046448;
    let staged = wide as float32;
    let zero: float32 = -0.0;
    let last_finite: float32 = 3.4028235677973366e38;
    let overflow: float32 = 1e39;
    let negative_overflow: float32 = -1e39;
    Io.Println(Math.Float32ToBits(above));
    Io.Println(Math.Float32ToBits(below));
    Io.Println(Math.Float32ToBits(tie));
    Io.Println(Math.Float32ToBits(negative));
    Io.Println(Math.Float64ToBits(wide));
    Io.Println(Math.Float32ToBits(staged));
    Io.Println(Math.Float32ToBits(zero));
    Io.Println(Math.Float32ToBits(last_finite));
    Io.Println(Math.Float32ToBits(overflow));
    Io.Println(Math.Float32ToBits(negative_overflow));
    Io.Println("decimal float32 passed");
}
"#;
    const EXPECTED: &[u8] = concat!(
        "1065353217\n1065353216\n1065353216\n3212836865\n",
        "4607182419068452864\n1065353216\n2147483648\n",
        "2139095039\n2139095040\n4286578688\ndecimal float32 passed\n",
    ).as_bytes();
    const BAD: &str = "fn main() { let out: float32 = 1e309; }\n";
    let fixture = Fixture(support::exclusive_temp_dir("decimal-float32-literals"));
    let root = &fixture.0;
    let env = fixture.environment("first");
    let cli = Path::new(env!("CARGO_BIN_EXE_wang"));
    let invoke = |executable: &Path, cwd: &Path, tail: &str, code: i32| {
        let mut image = windows_job::Image::new(executable);
        image.cwd = Some(cwd);
        image.tail = tail;
        image.environment = Some(&env);
        let out = image.capture_native_test(Duration::from_secs(20)).expect("own every stock process");
        assert!(out.issues.is_empty(), "{tail}: {:?}", out.issues);
        assert_eq!(out.status.as_ref().and_then(|s| s.code()), Some(code),
            "{tail}: {}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let source = root.join("main.wang");
    fs::write(root.join("wang.toml"), MANIFEST).unwrap();
    fs::write(&source, SOURCE).unwrap();
    let vm = invoke(cli, root, "run main.wang", 0);
    assert_eq!(vm.stdout, EXPECTED);
    assert!(vm.stderr.is_empty());

    let built = invoke(cli, root, "build-bin . --no-plugins --publish-new -o release-v1", 0);
    assert!(built.stderr.is_empty());
    let release = root.join("release-v1");
    let original = Generation::read(&release);
    original.validate("server", b"decimal float32 passed", b"not the decimal fixture");
    let native = invoke(&release.join(PRODUCT[0]), &release, "", 0);
    assert_eq!(native.stdout, EXPECTED);
    assert!(native.stderr.is_empty());

    fs::write(&source, BAD).unwrap();
    let checked = invoke(cli, root, "check main.wang --json", 1);
    assert!(checked.stderr.is_empty());
    let report: Value = serde_json::from_slice(&checked.stdout).unwrap();
    assert_eq!(report["format"], "wang-check/1");
    assert_eq!(report["ok"], false);
    let at = BAD.find("1e309").unwrap();
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row|
        row["code"] == "E_FLOAT_RANGE" && row["span"]["start"] == at && row["span"]["end"] == at + 5
    ));
    let refused = invoke(cli, root, "build-bin . --no-plugins --publish-new -o release-v2", 1);
    assert!(refused.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("E_FLOAT_RANGE"));
    assert!(!root.join("release-v2").exists());
    assert_eq!(Generation::read(&release), original);
    assert!(!fs::read_dir(root).unwrap().any(|entry| {
        entry.unwrap().file_name().to_string_lossy().starts_with(".wang-release-stage-")
    }));
}
