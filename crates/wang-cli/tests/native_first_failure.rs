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

fn run(exe: impl AsRef<Path>, cwd: &Path, args: &[&str]) -> Output {
    Command::new(exe.as_ref())
        .current_dir(cwd)
        .creation_flags(0x0800_0000)
        .env_remove("WANG_AOT_CC")
        .env_remove("WANG_AOT_MEMSTATS")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn standalone_first_trap_stops_before_later_argument_or_callee() {
    // A negative *standalone* fixture, not an always-failing Wang @test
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
