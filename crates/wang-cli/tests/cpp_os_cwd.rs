//! The working directory is process-global. Only the child may call set_cwd.
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use wang_core::{codegen::generate_with_plugins, driver::build_sources};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn cpp_directory_bridge_shares_only_path_checks() {
    let emit = |body: &str| {
        let files = [("main.wang".to_string(), format!("fn main() {{ {body} }}"))];
        let project = build_sources("main.wang", &files).unwrap();
        generate_with_plugins(&project, false).unwrap()
    };
    let query = emit("Sys.OsCwd();");
    assert!(!query.contains("namespace cpp_path {"));
    assert!(!query.contains("#define WANG_CPP_OS_SET_CWD"));
    let cwd = emit(r#"Sys.OsSetCwd(".");"#);
    assert!(cwd.contains("#define WANG_CPP_OS_SET_CWD"));
    assert!(cwd.contains("namespace cpp_path {"));
    assert!(!cwd.contains("namespace cpp_fs {"));
    assert!(!cwd.contains("w_fs_builtin("));
    let both = emit(r#"Sys.OsSetCwd("."); Sys.FsReadText("marker");"#);
    assert_eq!(both.matches("namespace cpp_path {").count(), 1);
    assert!(both.contains("namespace cpp_fs {"));
}

#[test]
fn cpp_cwd_matches_vm_for_isolated_and_default_roots() {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("wang-cpp-cwd-{}-{stamp}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let fixture = Fixture(dir);
    let dir = &fixture.0;
    let root = dir.join("sandbox");
    fs::create_dir_all(root.join("一 号/sub")).unwrap();
    fs::create_dir(root.join("second")).unwrap();
    fs::write(root.join("marker"), "original").unwrap();
    fs::write(root.join("second/marker"), "wrong root").unwrap();
    let outside = dir.join("sandbox-other");
    fs::create_dir(&outside).unwrap();

    #[cfg(unix)]
    let root = root.canonicalize().unwrap();
    #[cfg(unix)]
    let links = {
        std::os::unix::fs::symlink("一 号", root.join("inside")).unwrap();
        std::os::unix::fs::symlink("../sandbox-other", root.join("outside")).unwrap();
        true
    };
    #[cfg(windows)]
    let links = match std::os::windows::fs::symlink_dir("一 号", root.join("inside")) {
        Ok(()) => {
            std::os::windows::fs::symlink_dir("../sandbox-other", root.join("outside")).unwrap();
            true
        }
        Err(err) if err.raw_os_error() == Some(1314) => {
            eprintln!("directory symlink cases NOT RUN: {err}");
            false
        }
        Err(err) => panic!("cannot create directory symlink: {err}"),
    };
    #[cfg(not(any(unix, windows)))]
    let links = false;

    let source = dir.join("cwd_probe.wang");
    fs::write(&source, r#"
import os;

fn reject(path: string, kind: string) {
    let before = os.cwd();
    let result = Sys.OsSetCwd(path);
    Assert(!Json.AsBool(Json.Get(result, "ok")));
    AssertEq(Json.AsString(Json.Get(result, "kind")), kind);
    Assert(Json.AsString(Json.Get(result, "message")).Len() > 0);
    AssertEq(Json.AsString(Json.Get(result, "path")), path);
    AssertEq(Json.Type(Json.Get(result, "value")), "null");
    AssertEq(os.cwd(), before);
}

fn main() {
    let args = os.args();
    os.set_cwd("一 号");
    let first = os.cwd();
    Assert(first.EndsWith("一 号"));
    let moved = Sys.OsSetCwd("一 号/../second");
    Assert(Json.AsBool(Json.Get(moved, "ok")));
    AssertEq(Json.Type(Json.Get(moved, "value")), "null");
    Assert(os.cwd().EndsWith("second"));
    AssertEq(Json.AsString(Json.Get(Sys.FsReadText("marker"), "value")), "original");
    reject("", "InvalidPath");
    reject("absent", "NotFound");
    reject("marker", "IoError");
    reject("../sandbox-other", "SandboxViolation");
    reject(args.Get(0), "SandboxViolation");
    if (args.Len() > 1) {
        reject("inside", "SandboxViolation");
        reject("inside/sub", "SandboxViolation");
        reject("outside", "SandboxViolation");
    }
    Sys.FsRevoke("all");
    os.set_cwd(first);
    AssertEq(os.cwd(), first);
    os.set_cwd(".");
    Assert(os.cwd().EndsWith("sandbox"));
    AssertEq(Json.AsString(Json.Get(Sys.FsReadText("marker"), "kind")), "PermissionDenied");
    Io.Println("cwd ok");
}
"#).unwrap();
    let wang = env!("CARGO_BIN_EXE_wang");
    let build = Command::new(wang).current_dir(dir).env_remove("WANG_SANDBOX")
        .args(["build-cpp", "cwd_probe.wang", "--no-plugins", "-o", "cpp"])
        .output().unwrap();
    assert!(build.status.success(), "{build:?}");
    let app = dir.join("cpp").join(format!("cwd_probe{}", std::env::consts::EXE_SUFFIX));
    for explicit in [true, false] {
        for cpp in [false, true] {
            let mut command = if cpp {
                Command::new(&app)
            } else {
                let mut c = Command::new(wang);
                c.arg("run").arg(&source).arg("--");
                c
            };
            if explicit {
                command.current_dir(dir).env("WANG_SANDBOX", &root);
            } else {
                command.current_dir(&root).env_remove("WANG_SANDBOX");
            }
            command.arg(&outside);
            if links { command.arg("links"); }
            let run = command.output().unwrap();
            assert!(run.status.success(), "cpp={cpp} explicit={explicit}: {run:?}");
            assert_eq!(run.stdout, b"cwd ok\n");
            assert!(run.stderr.is_empty(), "{run:?}");
            assert!(!root.join("absent").exists());
        }
    }
}
