#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

mod support;

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CUI: u16 = 3;
const GUI: u16 = 2;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let dir = support::exclusive_temp_dir("windows-native-subsystem");
        fs::write(dir.join("probe.wang"), r#"
import fs;
extern "kernel32.dll" {
    fn GetConsoleWindow() -> int;
}
fn main() {
    Assert(GetConsoleWindow() == 0);
    fs.write_text("started.txt", "Wang main ran without a console");
}
"#).unwrap();
        Self(dir)
    }

    fn build(&self, subcommand: &str, folder: &str, mode: Option<&str>, hosted: bool) -> PathBuf {
        let mut command = Command::new(env!("CARGO_BIN_EXE_wang"));
        command.current_dir(&self.0)
            .args([subcommand, "probe.wang", "--no-plugins", "-o", folder])
            .creation_flags(CREATE_NO_WINDOW);
        if let Some(mode) = mode {
            command.args(["--mode", mode]);
        }
        if hosted {
            command.env("WANG_AOT_CC", "1");
        } else {
            command.env_remove("WANG_AOT_CC");
        }
        let output = command.output().unwrap();
        assert!(output.status.success(), "{subcommand} {mode:?}: {output:?}");
        let out = self.0.join(folder);
        let pack: serde_json::Value = serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
        assert_eq!(pack["target"], "bin-aot");
        assert_eq!(pack["mode"], mode.unwrap_or("server").to_ascii_lowercase());
        assert_eq!(pack["retention"]["pe_runtime"].is_object(), !hosted);
        out.join("probe.exe")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pe_subsystem_field(image: &[u8]) -> usize {
    assert_eq!(&image[..2], b"MZ");
    let pe = u32::from_le_bytes(image[0x3C..0x40].try_into().unwrap()) as usize;
    assert_eq!(&image[pe..pe + 4], b"PE\0\0");
    assert_eq!(&image[pe + 4..pe + 6], &0x8664u16.to_le_bytes());
    let optional = pe + 24;
    assert_eq!(&image[optional..optional + 2], &0x20Bu16.to_le_bytes());
    optional + 68
}

fn run_without_console(program: &Path) {
    let dir = program.parent().unwrap();
    let marker = dir.join("started.txt");
    assert!(!marker.exists());
    let status = Command::new(program).current_dir(dir)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .status().unwrap();
    assert!(status.success(), "{program:?}: {status:?}");
    assert_eq!(fs::read(marker).unwrap(), b"Wang main ran without a console");
}

#[test]
fn win64_app_subsystem_is_linked_without_changing_the_object_or_entry() {
    let fixture = Fixture::new();
    let default = fixture.build("build-bin", "default", None, false);
    let server = fixture.build("build-bin", "server", Some("server"), false);
    let app = fixture.build("build-bin", "app", Some("APP"), false);
    let app_build = fixture.build("build", "app-build", Some("app"), false);

    let console = fs::read(&default).unwrap();
    let offset = pe_subsystem_field(&console);
    assert_eq!(&console[offset..offset + 2], &CUI.to_le_bytes());
    assert_eq!(fs::read(&server).unwrap(), console);
    let mut expected_app = console;
    expected_app[offset..offset + 2].copy_from_slice(&GUI.to_le_bytes());
    for product in [&app, &app_build] {
        assert_eq!(fs::read(product).unwrap(), expected_app);
        assert_eq!(fs::read(product.with_extension("obj")).unwrap(),
            fs::read(default.with_extension("obj")).unwrap());
    }
    run_without_console(&default);
    run_without_console(&app);
}

#[test]
#[ignore = "requires the explicit hosted MSVC compiler and Windows SDK"]
fn win64_hosted_app_uses_the_gui_subsystem_with_working_crt_startup() {
    let fixture = Fixture::new();
    let server = fixture.build("build-bin", "hosted-server", Some("server"), true);
    let app = fixture.build("build-bin", "hosted-app", Some("app"), true);
    for (product, expected) in [(server, CUI), (app, GUI)] {
        let image = fs::read(&product).unwrap();
        let offset = pe_subsystem_field(&image);
        assert_eq!(&image[offset..offset + 2], &expected.to_le_bytes());
        run_without_console(&product);
    }
}
