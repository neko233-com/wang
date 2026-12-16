#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::{fs, path::{Path, PathBuf}, process::{Command, Output}};

#[path = "support/fixture_process.rs"]
mod fixture_process;
#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0); // only this test's exclusive directory
    }
}

fn run(image: impl AsRef<Path>, cwd: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(image.as_ref());
    command.current_dir(cwd)
        .env_remove("WANG_SANDBOX")
        .env_remove("WANG_AOT_CC")
        .env_remove("WANG_AOT_TIMING")
        .env_remove("WANG_AOT_MEMSTATS")
        .args(args);
    fixture_process::run(&mut command)
}

#[test]
fn thread_yield_completes_in_vm_and_cold_win64_root_and_worker() {
    let fixtures = [
        ("thread-yield-root", include_str!("../../../tests/fixtures/thread-yield-root.wang"),
            &b"before-yield\nafter-yield\n"[..]),
        ("thread-yield-worker", include_str!("../../../tests/fixtures/thread-yield-worker.wang"),
            &b"worker-yield: 17 true\n"[..]),
    ];
    let cli = env!("CARGO_BIN_EXE_wang");
    for (label, source, expected) in fixtures {
        let temp = Scratch(support::exclusive_temp_dir(label));
        let producer = temp.0.join("producer");
        let binary = temp.0.join("binary");
        let cwd = temp.0.join("empty-cwd");
        for dir in [&producer, &binary, &cwd] { fs::create_dir(dir).unwrap(); }
        let input = producer.join("entry.wang");
        fs::write(&input, source).unwrap();
        let vm = run(cli, &producer, &["run", "entry.wang"]);
        assert_eq!(vm.status.code(), Some(0), "{label}: {vm:?}");
        assert!(vm.stderr.is_empty(), "{label}: {vm:?}");
        assert_eq!(vm.stdout, expected, "{label}: {vm:?}");

        let build = run(cli, &producer, &["build", "entry.wang", "--no-plugins", "-o", "native"]);
        assert_eq!(build.status.code(), Some(0), "{label}: {build:?}");
        let output = producer.join("native");
        let pack: serde_json::Value = serde_json::from_slice(
            &fs::read(output.join("wang.pack.json")).unwrap(),
        ).unwrap();
        assert_eq!(pack["target"], "bin-aot");
        assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
        let file = pack["retention"]["image"]["file"].as_str().unwrap();
        let name = Path::new(file);
        assert_eq!(name.file_name().and_then(|s| s.to_str()), Some(file), "{pack}");
        assert_eq!(name.extension().and_then(|s| s.to_str()), Some("exe"), "{pack}");
        let original = output.join(name);
        let bytes = fs::read(&original).unwrap();
        assert!(bytes.len() >= 64 && bytes.starts_with(b"MZ"), "{file}");
        let pe = u32::from_le_bytes(bytes[0x3c..0x40].try_into().unwrap()) as usize;
        assert_eq!(bytes.get(pe..pe + 6), Some(&b"PE\0\0\x64\x86"[..]), "{file}");

        let image = binary.join(name);
        fs::copy(original, &image).unwrap();
        assert!(fs::read(&image).unwrap() == bytes, "{file}");
        fs::remove_file(input).unwrap();
        assert_eq!(fs::read_dir(&binary).unwrap().count(), 1);
        assert_eq!(fs::read_dir(&cwd).unwrap().count(), 0);
        let native = run(&image, &cwd, &[]);
        assert_eq!(native.status.code(), Some(0), "{label}: {native:?}");
        assert!(native.stderr.is_empty(), "{label}: {native:?}");
        assert_eq!(native.stdout, expected, "{label}: {native:?}");
    }
}
