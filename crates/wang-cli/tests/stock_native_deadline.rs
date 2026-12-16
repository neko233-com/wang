#![cfg(all(feature = "win64-stock-deadline-native", target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;
#[allow(dead_code)]
mod support;

use object::{Architecture, LittleEndian, NameOrOrdinal, Object, ObjectKind, ObjectSection};
use std::{
    collections::BTreeMap, env, ffi::OsString, fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::Duration,
};

const MANIFEST: &str = "[package]\nname='deadline'\nversion='0.1.0'\nentry='main.wang'\n";
const CLI: &str = env!("CARGO_BIN_EXE_wang");

struct Case(PathBuf);

impl Case {
    fn create(capture: i32) -> Self {
        let case = Self(support::exclusive_temp_dir("stock-native-deadline"));
        case.policy("[modules]\nallow=['Assert','Io','Task']\n");
        fs::write(case.0.join("main.wang"), format!(r#"
async fn echo(n: int32) -> int32 {{
    let timer: Task = Task.AfterMs(n);
    let ready: bool = await timer.Join();
    Assert(ready);
    return n;
}}
fn main() {{
    let pending: Task<int32> = Task.Launch(echo, {capture});
    let result: int32 = await pending;
    Io.Println(result);
}}
"#)).unwrap();
        case
    }

    fn policy(&self, clauses: &str) {
        fs::write(self.0.join("wang.toml"), format!("{MANIFEST}{clauses}")).unwrap();
    }

    fn run(&self, exe: &Path, cwd: &Path, tail: &str) -> windows_job::Capture {
        let system = PathBuf::from(env::var_os("SystemRoot").unwrap());
        let mut vars = BTreeMap::<&str, OsString>::new();
        for key in ["HOME", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "TEMP", "TMP", "WANG_HOME"] {
            vars.insert(key, self.0.clone().into());
        }
        vars.insert("PATH", system.join("System32").into());
        vars.insert("SYSTEMROOT", system.clone().into());
        vars.insert("WINDIR", system.into());
        let mut block = Vec::new();
        for (key, value) in vars {
            block.extend(key.encode_utf16());
            block.push(b'=' as u16);
            block.extend(value.encode_wide());
            block.push(0);
        }
        block.push(0);

        let mut image = windows_job::Image::new(exe);
        image.cwd = Some(cwd);
        image.tail = tail;
        image.environment = Some(&block);
        let out = image.capture(Some(Duration::from_secs(15))).unwrap();
        assert!(out.issues.is_empty(), "{tail}: {:?}", out.issues);
        out
    }

    fn cli(&self, arg: &str) -> windows_job::Capture {
        self.run(Path::new(CLI), &self.0, arg)
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        // This fixture exclusively reserved this case directory. Its held
        // process runner already proved every descendant gone before return.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn verify_standalone(bytes: &[u8]) {
    let image = object::read::pe::PeFile64::parse(bytes).unwrap();
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    assert_eq!(image.nt_headers().optional_header.subsystem.get(LittleEndian),
        object::pe::IMAGE_SUBSYSTEM_WINDOWS_CUI);
    assert_eq!(image.sections().filter_map(|s| s.file_range())
        .map(|(start, size)| start.checked_add(size).unwrap()).max(), Some(bytes.len() as u64));
    let imports: Vec<_> = image.imports().unwrap().collect::<object::Result<_>>().unwrap();
    assert!(imports.iter().all(|import| import.library().eq_ignore_ascii_case(b"kernel32.dll")));
    for need in [b"GetTickCount64".as_slice(), b"CreateThread", b"WaitForSingleObject",
                 b"GetThreadId", b"CloseHandle", b"CreateEventA", b"WriteFile", b"ExitProcess"] {
        assert!(imports.iter().any(|import| matches!(import.name(), NameOrOrdinal::Name(name) if name == need)), "missing {:?}", need);
    }
}

#[test]
#[ignore = "requires fresh measured production C/ASM, approved stock route, and held Windows PE runs"]
fn stock_native_deadline_publishes_a_real_source_free_pe_and_preserves_deadline_outcomes() {
    for (capture, rc, stdout, stderr) in [
        (7, 0, &b"7\n"[..], &b""[..]),
        (-1, 1, &b""[..], &b"E_TYPED_TASK_FAILED\n"[..]),
        (60_000, 1, &b""[..], &b"E_TYPED_TASK_TIMEOUT\n"[..]),
    ] {
        let case = Case::create(capture);
        let out = case.cli("build-bin main.wang --publish-new --no-plugins -o generation");
        assert_eq!(out.status.and_then(|s| s.code()), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
        let produced = case.0.join("generation");
        let mut members: Vec<_> = fs::read_dir(&produced).unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        members.sort();
        assert_eq!(members, ["deadline.exe", "deadline.obj", "wang.pack.json"]);
        let bytes = fs::read(produced.join("deadline.exe")).unwrap();
        verify_standalone(&bytes);
        let pack: serde_json::Value = serde_json::from_slice(&fs::read(produced.join("wang.pack.json")).unwrap()).unwrap();
        assert_eq!(pack["target"], "bin-aot");
        assert_eq!(pack["retention"]["format"], "wang-deadline-retention/1");
        assert_eq!(pack["retention"]["role"], "wang-win64-authored-deadline/1");
        assert_eq!(pack["retention"]["image"]["appended_bytes"], 0);
        assert_eq!(pack["retention"]["plugins"], false);

        let cold = case.0.join("cold");
        fs::create_dir(&cold).unwrap();
        let executable = cold.join("image.exe");
        fs::write(&executable, &bytes).unwrap();
        fs::remove_file(case.0.join("main.wang")).unwrap();
        fs::remove_file(case.0.join("wang.toml")).unwrap();
        let output = case.run(&executable, &cold, "");
        assert_eq!(output.status.and_then(|s| s.code()), Some(rc));
        assert_eq!(output.stdout, stdout);
        assert_eq!(output.stderr, stderr);
        assert_eq!(fs::read_dir(cold).unwrap().count(), 1);
    }
}

#[test]
#[ignore = "requires the same selected stock native release image as the positive deadline cases"]
fn stock_native_deadline_refusal_never_reserves_or_overwrites_a_generation() {
    let case = Case::create(7);
    let generation = case.0.join("generation");
    fs::create_dir(&generation).unwrap();
    let incumbent = generation.join("sentinel");
    fs::write(&incumbent, b"untouched").unwrap();
    let call = |tail| {
        let output = case.cli(tail);
        assert_eq!(output.status.and_then(|s| s.code()), Some(1), "{tail}");
        assert!(output.stdout.is_empty(), "{tail}");
        assert!(!case.0.join("fresh").exists(), "{tail}");
        assert_eq!(fs::read(&incumbent).unwrap(), b"untouched");
    };
    for tail in [
        "build-bin main.wang --publish-new --no-plugins -o generation",
        "build-bin main.wang --publish-new -o fresh",
        "build-bin main.wang --publish-new --no-plugins --mode app -o fresh",
        "build-bin main.wang --publish-new --no-plugins --target x86_64-pc-windows-msvc -o fresh",
        "build-bin main.wang --publish-new --no-plugins --vm -o fresh",
        "build-bin main.wang --publish-new --no-plugins --profile default -o fresh",
    ] { call(tail); }

    case.policy("[modules]\nallow=['Assert','Io']\n");
    call("build-bin main.wang --publish-new --no-plugins -o fresh");
    case.policy("[build]\nbefore='missing.wang'\n");
    call("build-bin main.wang --publish-new --no-plugins -o fresh");
    assert!(!fs::read_dir(&case.0).unwrap().any(|entry|
        entry.unwrap().file_name().to_string_lossy().starts_with(".wang-release-stage-")));
}
