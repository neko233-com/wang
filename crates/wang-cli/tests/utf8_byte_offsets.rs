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
        for name in ["main.wang", "native/main.exe", "native/main.obj", "native/wang.pack.json"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(self.0.join("native"));
        let _ = fs::remove_dir(&self.0);
    }
}

fn output(exe: impl AsRef<Path>, cwd: &Path, args: &[&str]) -> Output {
    Command::new(exe.as_ref())
        .current_dir(cwd)
        .creation_flags(0x0800_0000)
        .env("WANG_HOME", cwd.join("home"))
        .env_remove("WANG_AOT_CC")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn byte_and_view_decoding_report_the_same_utf8_sequence_start_in_vm_and_default_pe() {
    let scratch = Scratch(support::exclusive_temp_dir("utf8-byte-offset"));
    let dir = &scratch.0;
    let wang = env!("CARGO_BIN_EXE_wang");
    fs::write(dir.join("main.wang"), r#"
        fn main() {
            let args = Os.Args();
            if (args.Len() == 0) {
                let original = "e\u{301}\0\u{1f600}x";
                let data = original.AsBytes();
                let snapshot = data.AsString();
                let view_snapshot = data.View().Sub(1, 8).AsString();
                data.Set(0, 90);
                data.Set(1, 90);
                Io.Println("scalars={snapshot.Len()} zero={snapshot.IndexOf("\0")} x={snapshot.IndexOf("x")} bytes={snapshot.AsBytes().Len()}");
                Io.Println(snapshot.Substr(1, 3).AsBytes());
                Io.Println(snapshot.Substr(2, 1).AsBytes());
                Io.Println(snapshot.AsBytes());
                Io.Println(view_snapshot.AsBytes());
                return;
            }
            let data = Crypto.HexDecodeBytes(args[1]);
            if (args[0] == "view") {
                let text = data.View().Sub(1, data.Len()).AsString();
                Io.Println(text);
            } else {
                let text = data.AsString();
                Io.Println(text);
            }
            Io.Println("unexpected continuation");
        }
    "#).unwrap();

    let build = output(wang, dir, &["build-bin", "main.wang", "-o", "native"]);
    assert!(build.status.success(), "{build:?}");
    let pack: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("native/wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    let exe = dir.join("native/main.exe");
    let image = fs::read(&exe).unwrap();
    assert_eq!(&image[..2], b"MZ");
    let offset = u32::from_le_bytes(image[0x3c..0x40].try_into().unwrap()) as usize;
    assert_eq!(&image[offset..offset + 6], b"PE\0\0\x64\x86");

    let expected = concat!(
        "scalars=5 zero=2 x=4 bytes=9\n",
        "b\"cc8100f09f9880\"\nb\"00\"\nb\"65cc8100f09f988078\"\nb\"cc8100f09f9880\"\n",
    );
    for valid in [output(wang, dir, &["run", "main.wang"]), output(&exe, dir, &[])] {
        assert!(valid.status.success(), "{valid:?}");
        assert_eq!(valid.stdout, expected.as_bytes(), "{valid:?}");
        assert!(valid.stderr.is_empty(), "{valid:?}");
    }

    for (bytes, position) in [
        ("80", 0),                 // isolated continuation
        ("61c080", 1),             // invalid overlong leading byte
        ("00e08080", 1),           // overlong three-byte form, after NUL
        ("61cc81eda080", 3),       // encoded surrogate, after a combining scalar
        ("61f4908080", 1),         // above U+10FFFF
        ("6162e2827880", 2),       // third byte invalid, report the lead
        ("00f09f98", 1),           // truncated four-byte sequence
        ("6161616161616161616161ff", 11), // multi-digit byte offset
    ] {
        for target in ["bytes", "view"] {
            // Meaningful byte position is relative to the input to AsString,
            // not to the parent allocation of a nonzero-start memview.
            let arg = if target == "view" { format!("78{bytes}") } else { bytes.to_owned() };
            let vm = output(wang, dir, &["run", "main.wang", "--", target, &arg]);
            let pe = output(&exe, dir, &[target, &arg]);
            let message = format!("bytes.as_string: invalid UTF-8 at byte {position}");
            for bad in [vm, pe] {
                assert_eq!(bad.status.code(), Some(1), "{target} {bytes}: {bad:?}");
                assert!(bad.stdout.is_empty(), "{target} {bytes}: {bad:?}");
                assert!(String::from_utf8_lossy(&bad.stderr).lines().any(|line| line.ends_with(&message)),
                    "{target} {bytes}: {bad:?}");
            }
        }
    }
}
