#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use object::{
    pe::IMAGE_SUBSYSTEM_WINDOWS_CUI,
    read::pe::{ImageOptionalHeader, PeFile64},
    Architecture, Object,
};
use std::{
    fs,
    io::ErrorKind,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct Scratch {
    root: PathBuf,
    dir: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let temp = std::env::temp_dir();
        let root = fs::canonicalize(&temp).unwrap();
        for _ in 0..32 {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = temp.join(format!("wang child console {} {n}", std::process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => return Self { root, dir },
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("create isolated process test directory: {e}"),
            }
        }
        panic!("no exclusive process test directory available");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if fs::canonicalize(&self.dir)
            .is_ok_and(|resolved| resolved.parent() == Some(self.root.as_path()))
        {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

fn hidden(command: &mut Command) -> Output {
    let mut child = command
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|err| panic!("could not run {command:?}: {err}"));
    let deadline = Instant::now() + Duration::from_secs(30);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{command:?} did not finish in 30 seconds");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    child.wait_with_output().unwrap()
}

fn wang(dir: &Path) -> Command {
    let mut cli = Command::new(env!("CARGO_BIN_EXE_wang"));
    cli.current_dir(dir).env_remove("WANG_AOT_CC");
    cli
}

fn wang_path(path: &Path) -> String {
    let text = path.to_str().expect("UTF-8 fixture path");
    assert!(!text.contains('"'), "unexpected quote in a Windows path");
    format!("r#\"{text}\"#")
}

#[test]
fn sys_exec_console_child_is_not_visible_in_vm_or_native_pe() {
    let scratch = Scratch::new();
    let cwd = scratch.dir.join("child working directory");
    fs::create_dir(&cwd).unwrap();

    let probe = scratch.dir.join("console probe.exe");
    let rustc = std::env::var_os("RUSTC")
        .or_else(|| option_env!("RUSTC").map(Into::into))
        .unwrap_or_else(|| "rustc".into());
    let probe_source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/windows_child_probe.rs");
    let compile = hidden(
        Command::new(rustc)
            .current_dir(&scratch.dir)
            .args([
                "--edition=2021",
                "--target=x86_64-pc-windows-msvc",
                "-C",
                "debuginfo=0",
            ])
            .arg(&probe_source)
            .arg("-o")
            .arg(&probe),
    );
    assert!(compile.status.success(), "{compile:?}");
    let bytes = fs::read(&probe).unwrap();
    let console_image = PeFile64::parse(bytes.as_slice()).unwrap();
    assert_eq!(console_image.architecture(), Architecture::X86_64);
    assert_eq!(
        console_image.nt_headers().optional_header.subsystem(),
        IMAGE_SUBSYSTEM_WINDOWS_CUI
    );

    let driver = format!(
        "{}\nfn main() {{\n    run_child({}, {});\n}}\n",
        include_str!("support/windows_child_console.wang"),
        wang_path(&probe),
        wang_path(&cwd),
    );
    fs::write(scratch.dir.join("main.wang"), driver).unwrap();
    let vm = hidden(wang(&scratch.dir).args(["run", "main.wang"]));

    let build =
        hidden(wang(&scratch.dir).args(["build", "main.wang", "--no-plugins", "-o", "native"]));
    assert!(build.status.success(), "{build:?}");
    let out = scratch.dir.join("native");
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object(), "{pack}");
    let image = pack["retention"]["image"]["file"].as_str().unwrap();
    let native = hidden(Command::new(out.join(image)).current_dir(&scratch.dir));

    for (mode, output) in [("VM", vm), ("native", native)] {
        assert!(output.status.success(), "{mode}: {output:?}");
        assert!(output.stderr.is_empty(), "{mode}: {output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        let state = stdout
            .strip_prefix("23\nstdout[console-window=")
            .and_then(|text| {
                text.strip_suffix(
                "; stdin=nul; stdout=pipe; stderr=pipe\nargv=ok; cwd=ok\n]stderr[probe stderr\n]\n"
            )
            })
            .unwrap_or_else(|| panic!("{mode}: {stdout}"));
        let (window, count) = state
            .split_once("; visible=false; console-processes=")
            .unwrap_or_else(|| panic!("{mode}: {stdout}"));
        // These details can differ by Windows console host. A hidden HWND
        // does not imply a visible terminal or console-bound standard I/O.
        assert!(matches!(window, "true" | "false"), "{mode}: {stdout}");
        let count = count
            .parse::<u32>()
            .unwrap_or_else(|_| panic!("{mode}: {stdout}"));
        eprintln!("{mode}: console window handle present={window}, visible=false, console processes={count}");
    }
}
