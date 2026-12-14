#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

mod support;

use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const FIXTURE: &str = include_str!("../../../tests/b04-specialized-generic-literals.test.wang");
const EXPECTED: &[u8] = b"-128\n0\n1\ntrue\n";

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(exe: impl AsRef<Path>, root: &Path, args: &[&str]) -> Output {
    Command::new(exe.as_ref())
        .current_dir(root)
        .creation_flags(0x0800_0000)
        .env_remove("WANG_AOT_CC")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn contextual_generic_literals_match_source_archive_and_default_win64_pe() {
    let scratch = Scratch(support::exclusive_temp_dir("checked-generic-literals"));
    let root = &scratch.0;
    let wang = env!("CARGO_BIN_EXE_wang");
    fs::write(root.join("main.wang"), FIXTURE).unwrap();

    let archive = support::build_archive(root, "main.wang");
    let build = run(wang, root, &["build-bin", "main.wang", "--no-plugins", "-o", "native"]);
    assert!(build.status.success(), "{build:?}");
    let native = root.join("native");
    let receipt: serde_json::Value =
        serde_json::from_slice(&fs::read(native.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(receipt["target"], "bin-aot");
    assert!(receipt["retention"]["pe_runtime"].is_object(), "{receipt}");
    let exe = native.join(receipt["retention"]["image"]["file"].as_str().unwrap());
    assert!(fs::read(&exe).unwrap().starts_with(b"MZ"));

    for (output, archive) in [
        (run(wang, root, &["run", "main.wang"]), false),
        (run(wang, root, &["run", archive.to_str().unwrap()]), true),
        (run(exe, root, &[]), false),
    ] {
        assert!(output.status.success(), "{output:?}");
        assert_eq!(output.stdout, EXPECTED);
        assert!(support::app_stderr(&output.stderr, archive).is_empty(), "{output:?}");
    }
}
