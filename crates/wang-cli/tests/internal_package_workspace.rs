//! One checkout, one offline application and two explicitly declared packages.
#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::Duration,
};
use windows_job::{Capture, Image};

const CLI: &str = env!("CARGO_BIN_EXE_wang");
const FILES: &[(&str, &str)] = &[
    ("wang.project.toml", include_str!("../../../tests/fixtures/internal-package-workspace/wang.project.toml")),
    ("apps/demo/wang.toml", include_str!("../../../tests/fixtures/internal-package-workspace/apps/demo/wang.toml")),
    ("apps/demo/src/main.wang", include_str!("../../../tests/fixtures/internal-package-workspace/apps/demo/src/main.wang")),
    ("libs/workbench/wang.toml", include_str!("../../../tests/fixtures/internal-package-workspace/libs/workbench/wang.toml")),
    ("libs/workbench/src/lib.wang", include_str!("../../../tests/fixtures/internal-package-workspace/libs/workbench/src/lib.wang")),
    ("libs/tuning/wang.toml", include_str!("../../../tests/fixtures/internal-package-workspace/libs/tuning/wang.toml")),
    ("libs/tuning/src/lib.wang", include_str!("../../../tests/fixtures/internal-package-workspace/libs/tuning/src/lib.wang")),
];

struct Scratch {
    directory: PathBuf,
    environment: Vec<u16>,
    files: &'static [(&'static str, &'static str)],
}

impl Scratch {
    fn new() -> Self {
        assert!(FILES.iter().map(|(_, text)| text.len()).sum::<usize>() < 2 * 1024);
        Self::from_files(FILES)
    }

    fn from_files(files: &'static [(&'static str, &'static str)]) -> Self {
        let directory = support::exclusive_temp_dir("internal-package-workspace");
        assert!(files.iter().map(|(_, text)| text.len()).sum::<usize>() < 4 * 1024);
        let mut out = Self { directory, environment: Vec::new(), files };
        for (path, contents) in files {
            let path = out.path(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }
        fs::create_dir(out.path("temp")).unwrap();
        fs::create_dir(out.path("home")).unwrap();

        let mut values = BTreeMap::<&str, OsString>::new();
        for key in ["SYSTEMROOT", "WINDIR"] {
            if let Some(value) = env::var_os(key) { values.insert(key, value); }
        }
        for key in ["TEMP", "TMP"] {
            values.insert(key, out.path("temp").into());
        }
        for key in ["USERPROFILE", "LOCALAPPDATA", "WANG_HOME"] {
            values.insert(key, out.path("home").into());
        }
        // Checked source must not need Git, a real user profile, or a hosted linker.
        for (key, value) in [("PATH", ""), ("GIT_ALLOW_PROTOCOL", "none"), ("GIT_TERMINAL_PROMPT", "0")] {
            values.insert(key, value.into());
        }
        for (key, value) in values {
            out.environment.extend(key.encode_utf16());
            out.environment.push(b'=' as u16);
            out.environment.extend(value.encode_wide());
            out.environment.push(0);
        }
        out.environment.push(0);
        out
    }

    fn path(&self, path: &str) -> PathBuf { self.directory.join(path) }

    fn capture(&self, image: &Path, cwd: &Path, tail: &str, want: i32) -> Capture {
        let mut observed = None;
        let mut watch = |pid, _exited, _stdout: &[u8], _stderr: &[u8]| {
            if observed.replace(pid).is_some_and(|before| before != pid) {
                return Err(std::io::Error::other("unexpected package fixture Job root change"));
            }
            Ok(false)
        };
        let mut process = Image::new(image);
        process.cwd = Some(cwd);
        process.tail = tail;
        process.environment = Some(&self.environment);
        process.watch = Some(&mut watch);
        let receipt = process.capture_native_test(Duration::from_secs(20)).unwrap();
        assert!(observed.is_some(), "no process observed for {tail:?}");
        assert!(receipt.issues.is_empty(), "Job {tail:?}: {:?}", receipt.issues);
        assert_eq!(receipt.status.and_then(|status| status.code()), Some(want),
            "{tail:?}: {}\n{}", String::from_utf8_lossy(&receipt.stdout),
            String::from_utf8_lossy(&receipt.stderr));
        receipt
    }

    fn cli(&self, cwd: &str, tail: &str, want: i32) -> Capture {
        self.capture(Path::new(CLI), &self.path(cwd), tail, want)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // These are names in the directory exclusively created by this test.
        // Do not sweep package/cache directories, including on a failed proof.
        let mut inputs = std::collections::BTreeSet::new();
        for (path, _) in self.files {
            let owned = self.path(path);
            let _ = fs::remove_file(&owned);
            inputs.extend(owned.ancestors().skip(1).take_while(|parent| *parent != self.directory.as_path())
                .map(Path::to_path_buf));
        }
        for path in ["apps/demo/src/undeclared.wang", "native/demo.exe", "native/demo.obj", "native/wang.pack.json"] {
            let _ = fs::remove_file(self.path(path));
        }
        for dir in ["native", "temp", "home", "apps/demo/src", "apps/demo", "apps",
            "libs/workbench/src", "libs/workbench", "libs/tuning/src", "libs/tuning", "libs"] {
            let _ = fs::remove_dir(self.path(dir));
        }
        let mut inputs = inputs.into_iter().collect::<Vec<_>>();
        inputs.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
        for path in inputs { let _ = fs::remove_dir(path); }
        let _ = fs::remove_dir(&self.directory);
    }
}

fn only_error(capture: &Capture) -> serde_json::Value {
    assert!(capture.stdout.is_empty(), "failed check must have no stdout");
    let mut lines = std::str::from_utf8(&capture.stderr).unwrap().lines();
    let row: serde_json::Value = serde_json::from_str(lines.next().expect("one JSON diagnostic")).unwrap();
    assert!(lines.next().is_none(), "{row}: expected one diagnostic");
    assert_eq!(row["severity"], "error");
    row
}

#[test]
fn same_checkout_declared_siblings_work_offline_in_stock_check_run_and_native() {
    let scratch = Scratch::new();
    let checked = scratch.cli(".", "check --all --profile offline", 0);
    assert!(checked.stderr.is_empty(), "{:?}", checked.stderr);
    assert!(std::str::from_utf8(&checked.stdout).unwrap()
        .contains("workspace: 3 member(s), 3 ok, 0 failed"));
    let nested = scratch.cli("apps/demo/src", "check main.wang --profile offline", 0);
    assert!(nested.stderr.is_empty(), "{:?}", nested.stderr);
    assert!(std::str::from_utf8(&nested.stdout).unwrap().contains("ok: 3 module(s)"));

    let source = scratch.cli(".", "run apps/demo --profile offline", 0);
    assert_eq!(source.stdout, b"42\n");
    assert!(source.stderr.is_empty(), "{:?}", source.stderr);
    let compile = scratch.cli(".", "build-bin apps/demo --profile offline --no-plugins -o native", 0);
    assert!(compile.stderr.is_empty(), "{:?}", compile.stderr);
    let pack: serde_json::Value =
        serde_json::from_slice(&fs::read(scratch.path("native/wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object());
    let exe = scratch.path("native/demo.exe");
    let size = fs::metadata(&exe).unwrap().len();
    assert!((64..2 * 1024 * 1024).contains(&size), "unexpected PE fixture size: {size}");
    let bytes = fs::read(&exe).unwrap();
    assert_eq!(&bytes[..2], b"MZ");
    let header = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
    assert_eq!(&bytes[header..header + 6], b"PE\0\0\x64\x86");
    let native = scratch.capture(&exe, &scratch.path("temp"), "", 0);
    assert_eq!(native.stdout, source.stdout);
    assert_eq!(native.stderr, source.stderr);

    let denied = only_error(&scratch.cli(".", "check apps/demo --profile restricted --error-format json", 1));
    assert_eq!(denied["code"], "E_MODULE_DENIED");
    assert!(denied["message"].as_str().unwrap().contains("module `tuning`"), "{denied}");
    assert!(denied["file"].as_str().unwrap().replace('\\', "/").ends_with("/libs/workbench/src/lib.wang"));

    // The package is already loaded through workbench and is allowed by the
    // application profile. Neither fact creates an undeclared direct edge.
    fs::write(scratch.path("apps/demo/src/undeclared.wang"),
        "import workbench; import tuning; fn main() {}").unwrap();
    let undeclared = only_error(&scratch.cli(".",
        "check apps/demo/src/undeclared.wang --profile offline --error-format json", 1));
    assert!(undeclared["message"].as_str().unwrap().contains("not declared in wang.toml [dependencies]"),
        "{undeclared}");

    // An existing subdirectory with a usable parent manifest is not a package.
    let manifest = scratch.path("apps/demo/wang.toml");
    let contents = fs::read_to_string(&manifest).unwrap();
    let nested_manifest = contents.replace("../../libs/workbench", "../../libs/workbench/src");
    assert_ne!(contents, nested_manifest);
    fs::write(manifest, nested_manifest).unwrap();
    let exact = only_error(&scratch.cli(".", "check apps/demo --profile offline --error-format json", 1));
    let message = exact["message"].as_str().unwrap().replace('\\', "/");
    assert!(message.contains("cannot read") && message.contains("/libs/workbench/src/wang.toml"), "{exact}");
    for dir in ["home", "temp"] {
        assert!(fs::read_dir(scratch.path(dir)).unwrap().next().is_none(), "residual {dir} entries");
    }
    for path in ["apps/demo/wang.lock", "libs/tuning/wang.lock", "libs/workbench/wang.lock"] {
        assert!(!scratch.path(path).exists(), "path-only fixture must not write locks");
    }
}

const AFFECTED_FILES: &[(&str, &str)] = &[
    ("wang.project.toml", "[workspace]\nrecursive=false\nmembers=['libs/unrelated','libs/facade/core','.','libs/facade']\n"),
    ("wang.toml", "[package]\nname='app'\nentry='src/main.wang'\n[dependencies]\nfacade={path='libs/facade'}\n[modules]\nallow=['Io','facade','one','two']\n\n[modules.profiles.\"--private\"]\nallow=[]\n"),
    ("src/main.wang", "import facade;\nfn main() { Io.Println(facade.answer()); }\n"),
    ("libs/facade/wang.toml", "[package]\nname='facade'\nentry='src/lib.wang'\n[dependencies]\none={path='core'}\ntwo={path='core'}\n[modules]\nallow=['one','two']\n\n[modules.profiles.\"--private\"]\nallow=[]\n"),
    ("libs/facade/src/lib.wang", "import one;\nimport two;\npub fn answer() -> int { return one.value() + two.value(); }\n"),
    ("libs/facade/core/wang.toml", "[package]\nname='shared'\nentry='src/lib.wang'\n\n[modules.profiles.\"--private\"]\nallow=[]\n"),
    ("libs/facade/core/src/lib.wang", "pub fn value() -> int { return 21; }\n"),
    ("libs/unrelated/wang.toml", "[package]\nname='unrelated'\nentry='src/lib.wang'\n\n[modules.profiles.\"--private\"]\nallow=[]\n"),
    ("libs/unrelated/src/lib.wang", "pub fn value() -> int { return 9; }\n"),
    ("libs/facade/undeclared/wang.toml", "[package]\nname='foreign'\nentry='src/lib.wang'\n"),
    ("libs/facade/undeclared/src/lib.wang", "pub fn value() -> int { return 3; }\n"),
    ("notes.txt", "An unknown change must not produce a partial test plan.\n"),
];

#[test]
fn stock_workspace_affected_prioritizes_transitive_canonical_owners_without_running_tests() {
    use serde_json::{json, Value};
    let scratch = Scratch::from_files(AFFECTED_FILES);
    let plan = |tail: &str, status| -> Value {
        let output = scratch.cli(".", tail, status);
        assert!(output.stderr.is_empty(), "{:?}", output.stderr);
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let run = scratch.cli(".", "run .", 0);
    assert_eq!(run.stdout, b"42\n");
    assert!(run.stderr.is_empty());
    let ordinary = plan("workspace-plan .", 0);
    assert_eq!(ordinary["format"], "wang-workspace-plan/1");
    assert_eq!(ordinary["plan"]["members"].as_array().unwrap().len(), 4);
    let view = plan("workspace-plan . --profile=--private --changed libs/facade/core/src/lib.wang --changed libs/facade/core/src/lib.wang", 0);
    assert_eq!(view["format"], "wang-workspace-affected/1");
    assert_eq!(view["plan"]["selection"], "affected");
    assert_eq!(view["plan"]["coverage"], "declared-package-edges");
    assert_eq!(view["plan"]["may_skip_unlisted"], false);
    assert_eq!(view["plan"]["changed"], json!(["libs/facade/core/src/lib.wang"]));
    assert_eq!(view["plan"]["ready_batches"], json!([["libs/facade/core"], ["libs/facade"], ["."]]));
    assert_eq!(view["plan"]["test_owner_labels"], json!(["libs/facade/core", "libs/facade", "."]));
    assert_eq!(view["plan"]["profile"], "--private");
    assert!(view["plan"].get("test_targets").is_none());
    let full = plan("workspace-plan . --changed libs/unrelated/wang.toml", 0);
    assert_eq!(full["plan"]["selection"], "full");
    assert_eq!(full["plan"]["full_reasons"], json!(["member-configuration-changed"]));
    assert_eq!(full["plan"]["test_owner_labels"].as_array().unwrap().len(), 4);
    for (argument, code) in [
        ("../outside.wang", "E_WORKSPACE_AFFECTED_PATH"),
        ("libs/facade/core/src/missing.wang", "E_WORKSPACE_AFFECTED_PATH"),
        ("libs/facade/Core/src/lib.wang", "E_WORKSPACE_AFFECTED_PATH"),
        ("libs/facade/undeclared/src/lib.wang", "E_WORKSPACE_AFFECTED_OWNER"),
        ("notes.txt", "E_WORKSPACE_AFFECTED_KIND"),
    ] {
        let refused = plan(&format!("workspace-plan . --changed {argument}"), 1);
        assert_eq!(refused["ok"], false);
        assert!(refused["plan"].is_null());
        assert_eq!(refused["diagnostics"][0]["code"], code);
    }
    assert!(!scratch.path("wang.lock").exists());
    assert!(!scratch.path("build").exists());
    assert!(fs::read_dir(scratch.path("home")).unwrap().next().is_none());
}

const MEMBER_TEST_FILES: &[(&str, &str)] = &[
    ("wang.project.toml", "[workspace]\nrecursive=false\nmembers=['sibling','nested','.']\n"),
    ("wang.toml", "[package]\nname='app'\nentry='src/root.test.wang'\n[dependencies]\nnested={path='nested'}\n"),
    ("src/root.test.wang", "import nested;\n@test fn root_case() { AssertEq(nested.answer(), 42); }\n"),
    ("nested/wang.toml", "[package]\nname='nested'\nentry='src/lib.wang'\n"),
    ("nested/src/lib.wang", "pub fn answer() -> int { return 42; }\n@test fn imported_not_a_root_case() { Assert(false); }\n"),
    ("nested/src/nested.test.wang", "@test fn nested_case() { Assert(true); }\n"),
    ("sibling/wang.toml", "[package]\nname='sibling'\nentry='src/sibling.test.wang'\n"),
    ("sibling/src/sibling.test.wang", "@test fn unselected_sibling() { Assert(false); }\n"),
    ("sibling/hidden/wang.toml", "not a valid manifest; existence alone is an undeclared boundary"),
];

#[test]
fn stock_workspace_member_lists_and_runs_only_checked_entry_cases() {
    use serde_json::{json, Value};
    let scratch = Scratch::from_files(MEMBER_TEST_FILES);
    for (id, case, file) in [
        (".", "root_case", "src/root.test.wang"),
        ("nested", "nested_case", "src/nested.test.wang"),
    ] {
        let listed = scratch.cli(".", &format!("test . --workspace-member={id} --list --json"), 0);
        assert!(listed.stderr.is_empty(), "{:?}", listed.stderr);
        let doc: Value = serde_json::from_slice(&listed.stdout).unwrap();
        assert_eq!(doc["format"], "wang-tests/1");
        assert_eq!(doc["ok"], true);
        assert_eq!(doc["workspace_member"], id);
        assert_eq!(doc["files"], 1);
        assert_eq!(doc["total"], 1);
        assert_eq!(doc["runnable"], 1);
        assert_eq!(doc["tests"][0]["file"], json!(file));
        assert_eq!(doc["tests"][0]["function"], json!(case));
        let ran = scratch.cli(".", &format!("test . --workspace-member={id} --strict"), 0);
        assert!(ran.stderr.is_empty(), "{:?}", ran.stderr);
        let report = std::str::from_utf8(&ran.stdout).unwrap();
        assert!(report.contains(&format!("test {file}::{case} ... ok")), "{report}");
        assert!(report.contains("1 passed, 0 skipped, 0 failed, 1 total"), "{report}");
        for unexpected in ["imported_not_a_root_case", "unselected_sibling"] {
            assert!(!report.contains(unexpected), "{report}");
        }
    }
    let refused = scratch.cli(".", "test . --workspace-member=sibling --list --json", 1);
    assert!(refused.stderr.is_empty(), "{:?}", refused.stderr);
    let failure: Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(failure["ok"], false);
    assert_eq!(failure["tests"], json!([]));
    assert!(failure["diagnostics"][0]["message"].as_str().unwrap().contains("E_WORKSPACE_TEST_OWNER"));
    let refused = scratch.cli(".", "test . --workspace-member=Nested --strict", 1);
    assert!(refused.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("E_WORKSPACE_TEST_MEMBER"));
    for path in ["wang.lock", "nested/wang.lock", "sibling/wang.lock", "build"] {
        assert!(!scratch.path(path).exists(), "unexpected side effect: {path}");
    }
    assert!(fs::read_dir(scratch.path("home")).unwrap().next().is_none());
    assert!(fs::read_dir(scratch.path("temp")).unwrap().next().is_none());
}
