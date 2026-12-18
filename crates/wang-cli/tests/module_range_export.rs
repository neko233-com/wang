#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[allow(dead_code)]
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::{Path, PathBuf}, time::Duration};
use windows_job::{Capture, Image};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        for file in ["Main.wang", "wang.toml"] {
            let _ = fs::remove_file(self.0.join(file));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn invoke(root: &Path, code: i32) -> Capture {
    invoke_command(root, "module export-range .", code)
}

fn invoke_command(root: &Path, command_tail: &str, code: i32) -> Capture {
    let mut command = Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
    command.cwd = Some(root);
    command.tail = command_tail;
    let capture = command.capture_native_test(Duration::from_secs(20)).expect("owned module export");
    assert!(capture.issues.is_empty(), "{:?}", capture.issues);
    assert_eq!(capture.status.and_then(|status| status.code()), Some(code), "{:?}", capture.stderr);
    capture
}

fn only_original_inputs(root: &Path, manifest: &[u8], source: &[u8]) {
    assert_eq!(fs::read(root.join("wang.toml")).unwrap(), manifest);
    assert_eq!(fs::read(root.join("Main.wang")).unwrap(), source);
    let names: BTreeSet<_> = fs::read_dir(root).unwrap()
        .map(|item| item.unwrap().file_name()).collect();
    assert_eq!(names, BTreeSet::from(["Main.wang", "wang.toml"].map(std::ffi::OsString::from)));
}

// Independent WANGTR01 wire decoder for this tiny two-member fixture,
// not an assertion against the same source-bundle writer's in-memory data.
fn assert_wire(frame: &[u8], stderr_label: &[u8], kind: &str, source: &[u8], manifest: &[u8]) {
    fn read<'a>(bytes: &mut &'a [u8], len: usize) -> &'a [u8] {
        assert!(len <= bytes.len(), "truncated range frame");
        let (head, tail) = bytes.split_at(len);
        *bytes = tail;
        head
    }

    let mut bytes = frame;
    assert_eq!(read(&mut bytes, 8), b"WANGTR01");
    assert_eq!(u16::from_le_bytes(read(&mut bytes, 2).try_into().unwrap()), 2);
    for (path, input) in [(b"Main.wang".as_slice(), source), (b"wang.toml".as_slice(), manifest)] {
        let path_len = usize::from(u16::from_le_bytes(read(&mut bytes, 2).try_into().unwrap()));
        assert_eq!(read(&mut bytes, path_len), path);
        assert_eq!(u64::from_le_bytes(read(&mut bytes, 8).try_into().unwrap()), input.len() as u64);
        let sha: [u8; 32] = Sha256::digest(input).into();
        assert_eq!(read(&mut bytes, 32), sha.as_slice());
    }
    let header_len = frame.len() - bytes.len();
    let content_id = format!("{:x}", Sha256::digest(&frame[..header_len]));
    let label = String::from_utf8_lossy(stderr_label).replace("\r\n", "\n");
    assert_eq!(label, format!("[wang] {kind}-frame content_id={content_id}\n"));
    assert_eq!(read(&mut bytes, source.len()), source);
    assert_eq!(read(&mut bytes, manifest.len()), manifest);
    assert!(bytes.is_empty());
}

#[test]
fn stock_ordinary_export_writes_exact_frame_without_project_changes() {
    let fixture = Fixture(support::exclusive_temp_dir("ordinary-export-cli"));
    let root = &fixture.0;
    let source = b"pub fn Answer() -> int32 { return 42; }\r\n";
    let ordinary = "[package]\r\nname='tiny'\r\nversion='1.1.0'\r\nentry='Main.wang'\r\n\
        # Original ordinary manifest bytes must survive.\r\n";
    fs::write(root.join("Main.wang"), source).unwrap();
    fs::write(root.join("wang.toml"), ordinary.as_bytes()).unwrap();
    let out = invoke_command(root, "module export .", 0);
    assert_wire(&out.stdout, &out.stderr, "module", source, ordinary.as_bytes());
    only_original_inputs(root, ordinary.as_bytes(), source);

    let range = format!("{ordinary}\r\n[package.metadata.wang_resolve]\r\nversion=1\r\n");
    fs::write(root.join("wang.toml"), range.as_bytes()).unwrap();
    let refused = invoke_command(root, "module export .", 1);
    assert!(refused.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("E_STORE_BUNDLE_SOURCE"));
    only_original_inputs(root, range.as_bytes(), source);

    let prior = invoke(root, 0);
    assert_wire(&prior.stdout, &prior.stderr, "range", source, range.as_bytes());
    only_original_inputs(root, range.as_bytes(), source);

    let invalid = ordinary.replace("version='1.1.0'", "version='1.1'");
    fs::write(root.join("wang.toml"), invalid.as_bytes()).unwrap();
    let refused = invoke_command(root, "module export .", 1);
    assert!(refused.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("E_STORE_BUNDLE_SOURCE"));
    only_original_inputs(root, invalid.as_bytes(), source);

    let imported = b"import \"missing.wang\";\r\npub fn Answer() -> int32 { return 42; }\r\n";
    fs::write(root.join("wang.toml"), ordinary.as_bytes()).unwrap();
    fs::write(root.join("Main.wang"), imported).unwrap();
    let refused = invoke_command(root, "module export .", 1);
    assert!(refused.stdout.is_empty());
    let error = String::from_utf8_lossy(&refused.stderr);
    assert!(error.contains("E_STORE_BUNDLE_SOURCE") && error.contains("without imports"));
    only_original_inputs(root, ordinary.as_bytes(), imported);
}

#[test]
fn stock_verify_checks_exact_ordinary_bundle_payload_without_importing() {
    struct BundleFile(PathBuf);
    impl Drop for BundleFile {
        fn drop(&mut self) { let _ = fs::remove_file(&self.0); }
    }

    let fixture = Fixture(support::exclusive_temp_dir("ordinary-verify-cli"));
    let root = &fixture.0;
    let source = b"pub fn Answer() -> int32 { return 42; }\r\n";
    let ordinary = "[package]\r\nname='tiny'\r\nversion='1.1.0'\r\nentry='Main.wang'\r\n";
    fs::write(root.join("Main.wang"), source).unwrap();
    fs::write(root.join("wang.toml"), ordinary).unwrap();
    let exported = invoke_command(root, "module export .", 0);
    assert_wire(&exported.stdout, &exported.stderr, "module", source, ordinary.as_bytes());
    let header_len = exported.stdout.len() - source.len() - ordinary.len();
    let pin = format!("{:x}", Sha256::digest(&exported.stdout[..header_len]));
    let path = root.join("Module.wangtr");
    fs::File::create_new(&path).unwrap();
    let file = BundleFile(path);
    let verify = |pin: &str, code| {
        invoke_command(root, &format!("module verify \"{}\" --content-id {pin}", file.0.display()), code)
    };
    let refuse = |pin: &str, bytes: &[u8], reason: &str| {
        fs::write(&file.0, bytes).unwrap();
        let out = verify(pin, 1);
        assert!(out.stdout.is_empty());
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(error.contains("E_STORE_BUNDLE_VERIFY") && error.contains(reason), "{error}");
        assert_eq!(fs::read(&file.0).unwrap(), bytes);
    };
    fs::write(&file.0, &exported.stdout).unwrap();
    let ok = verify(&pin, 0);
    assert_eq!(ok.stdout, format!("verified {pin}\n").as_bytes());
    assert!(ok.stderr.is_empty());
    assert_eq!(fs::read(&file.0).unwrap(), exported.stdout);

    let wrong_prefix = if pin.starts_with('0') { '1' } else { '0' };
    let wrong = format!("{wrong_prefix}{}", &pin[1..]);
    refuse(&wrong, &exported.stdout, "canonical index does not match");
    let mut body = exported.stdout.clone();
    body[header_len] ^= 1;
    refuse(&pin, &body, "actual module bytes do not match");
    let mut trailing = exported.stdout.clone();
    trailing.push(0);
    refuse(&pin, &trailing, "framing was refused");

    let range = format!("{ordinary}\r\n[package.metadata.wang_resolve]\r\nversion=1\r\n");
    fs::write(root.join("wang.toml"), &range).unwrap();
    let planned = invoke(root, 0);
    assert_wire(&planned.stdout, &planned.stderr, "range", source, range.as_bytes());
    let header_len = planned.stdout.len() - source.len() - range.len();
    let range_pin = format!("{:x}", Sha256::digest(&planned.stdout[..header_len]));
    refuse(&range_pin, &planned.stdout, "planning frames are not admitted");

    fs::write(root.join("wang.toml"), ordinary).unwrap();
    drop(file);
    only_original_inputs(root, ordinary.as_bytes(), source);
}

#[test]
fn stock_range_export_writes_exact_frame_and_never_writes_project_state() {
    let fixture = Fixture(support::exclusive_temp_dir("range-export-cli"));
    let root = &fixture.0;
    let source = b"pub fn Answer() -> int32 { return 42; }\r\n";
    let ordinary = "[package]\r\nname='tiny'\r\nversion='1.1.0'\r\nentry='Main.wang'\r\n";
    let m = format!("{ordinary}\r\n# bytes must remain original\r\n\
        [package.metadata.wang_resolve]\r\nversion=1\r\n\
        [package.metadata.wang_resolve.dependencies.common]\r\n\
        origin='https://example.org/studio/modules'\r\nsubdir='lib/Common'\r\n\
        module='common'\r\nrequirement='^1.2.3'\r\n");
    fs::write(root.join("Main.wang"), source).unwrap();
    fs::write(root.join("wang.toml"), m.as_bytes()).unwrap();
    let out = invoke(root, 0);
    assert_wire(&out.stdout, &out.stderr, "range", source, m.as_bytes());
    only_original_inputs(root, m.as_bytes(), source);

    for invalid in [ordinary.to_owned(), m.replace("version=1\r\n", "version=2\r\n")] {
        fs::write(root.join("wang.toml"), invalid.as_bytes()).unwrap();
        let out = invoke(root, 1);
        assert!(out.stdout.is_empty(), "an invalid release escaped the output gate");
        assert!(String::from_utf8_lossy(&out.stderr).contains("E_STORE_BUNDLE_SOURCE"));
        only_original_inputs(root, invalid.as_bytes(), source);
    }
}
