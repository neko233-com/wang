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
    ("apps/demo/src/Main.wang", include_str!("../../../tests/fixtures/internal-package-workspace/apps/demo/src/Main.wang")),
    ("libs/workbench/wang.toml", include_str!("../../../tests/fixtures/internal-package-workspace/libs/workbench/wang.toml")),
    ("libs/workbench/src/Lib.wang", include_str!("../../../tests/fixtures/internal-package-workspace/libs/workbench/src/Lib.wang")),
    ("libs/tuning/wang.toml", include_str!("../../../tests/fixtures/internal-package-workspace/libs/tuning/wang.toml")),
    ("libs/tuning/src/Lib.wang", include_str!("../../../tests/fixtures/internal-package-workspace/libs/tuning/src/Lib.wang")),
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
fn stock_affected_check_reads_the_fresh_held_member_config() {
    use std::os::windows::fs::OpenOptionsExt;
    const INITIAL: &str = "[package]\r\nname='shared'\r\nversion='1.0.0'\r\nentry='src/lib.wang'\r\n";
    const INCOMPATIBLE: &str = "[package]\r\nname='shared'\r\nversion='2.0.0'\r\nentry='src/lib.wang'\r\n";
    const REPLACEMENT: &str = "[package]\r\nname='shared'\r\nversion='1.0.1'\r\nentry='src/lib.wang'\r\n";
    const INPUTS: &[(&str, &str)] = &[
        ("wang.project.toml", "[workspace]\nrecursive=false\nmembers=['server','shared']\n"),
        ("server/wang.toml", concat!(
            "[package]\nname='server'\nentry='src/main.wang'\n",
            "[dependencies]\nshared={local_package={path='../shared', require='^1.0.0'}}\n",
            "[modules]\nallow=['shared']\n",
        )),
        ("server/src/main.wang", "import shared; fn main() -> int32 { return shared.Value(); }\n"),
        ("shared/wang.toml", INITIAL),
        ("shared/src/lib.wang", "pub fn Value() -> int32 { return 7; }\n"),
        ("shared/next.toml", INCOMPATIBLE),
        ("shared/ready.toml", REPLACEMENT),
    ];
    let scratch = Scratch::from_files(INPUTS);
    let config = scratch.path("shared/wang.toml");
    let check = |changed: &str, want| {
        let capture = scratch.cli(".", &format!("check . --affected --changed {changed}"), want);
        assert!(capture.stderr.is_empty(), "{:?}", capture.stderr);
        let row: serde_json::Value = serde_json::from_slice(&capture.stdout).unwrap();
        assert_eq!(row["format"], "wang-workspace-affected-check/1");
        assert_eq!(row["ok"], want == 0);
        assert_eq!(row["may_skip_unlisted"], false);
        assert_eq!(row["production_full_gate"], false);
        row
    };
    let full = |row: serde_json::Value| {
        assert_eq!(row["selection"]["selection"], "full");
        assert_eq!(row["selection"]["ready_batches"], serde_json::json!([["shared"], ["server"]]));
        assert_eq!(row["checked"], serde_json::json!(["shared", "server"]));
    };
    let rejected = |row: serde_json::Value, expected: &str| {
        assert!(row["selection"].is_null(), "{row}");
        assert_eq!(row["checked"], serde_json::json!([]));
        assert_eq!(row["diagnostics"]["items"][0]["code"], expected);
    };

    full(check("shared/wang.toml", 0));
    assert_eq!(fs::read(&config).unwrap(), INITIAL.as_bytes());

    fs::rename(scratch.path("shared/next.toml"), &config).unwrap();
    rejected(check("shared/wang.toml", 1), "E_WORKSPACE_LOCAL_VERSION");
    assert_eq!(fs::read(&config).unwrap(), INCOMPATIBLE.as_bytes());

    fs::rename(scratch.path("shared/ready.toml"), &config).unwrap();
    full(check("shared/wang.toml", 0));

    // The ordinary bytes are readable. The plan itself must still refuse
    // to use that configuration as authority while a writer has access.
    const SHARE_READ_WRITE_DELETE: u32 = 7;
    let writer = fs::OpenOptions::new().write(true)
        .share_mode(SHARE_READ_WRITE_DELETE).open(&config).unwrap();
    assert_eq!(fs::read(&config).unwrap(), REPLACEMENT.as_bytes());
    rejected(check("server/src/main.wang", 1), "E_WORKSPACE_PLAN_MANIFEST");
    drop(writer);
    assert_eq!(fs::read(&config).unwrap(), REPLACEMENT.as_bytes());
    assert!(!scratch.path("server/wang.lock").exists());
    assert!(!scratch.path("shared/wang.lock").exists());
    assert!(fs::read_dir(scratch.path("home")).unwrap().next().is_none());
}

#[test]
fn stock_affected_check_reads_the_fresh_ordinary_selected_source() {
    use std::os::windows::fs::OpenOptionsExt;
    const GOOD: &str = "pub fn Value() -> int32 { return 7; }\n";
    const REPLACEMENT: &str = "pub fn Value() -> bool { return true; }\n";
    const RESTORED: &str = "pub fn Value() -> int32 { return 9; }\n";
    const INPUTS: &[(&str, &str)] = &[
        ("wang.project.toml", "[workspace]\nrecursive=false\nmembers=['server','shared']\n"),
        ("server/wang.toml", concat!(
            "[package]\nname='server'\nentry='src/main.wang'\n",
            "[dependencies]\nshared={local_package={path='../shared', require='^1.0.0'}}\n",
            "[modules]\nallow=['shared']\n",
        )),
        ("server/src/main.wang", "import shared; fn main() -> int32 { return shared.Value(); }\n"),
        ("shared/wang.toml", "[package]\nname='shared'\nversion='1.0.0'\nentry='src/Value Source.wang'\n"),
        ("shared/src/Value Source.wang", GOOD),
        ("shared/src/Value Pending.wang", REPLACEMENT),
        ("shared/src/Value Ready.wang", RESTORED),
    ];
    let scratch = Scratch::from_files(INPUTS);
    let check_named = |changed: &str, want| {
        let capture = scratch.cli(".", &format!("check . --affected --changed \"{changed}\""), want);
        assert!(capture.stderr.is_empty(), "{:?}", capture.stderr);
        let row: serde_json::Value = serde_json::from_slice(&capture.stdout).unwrap();
        assert_eq!(row["format"], "wang-workspace-affected-check/1");
        assert_eq!(row["ok"], want == 0);
        assert_eq!(row["may_skip_unlisted"], false);
        assert_eq!(row["production_full_gate"], false);
        row
    };

    assert_eq!(check_named("shared/src/Value Source.wang", 0)["checked"],
        serde_json::json!(["shared", "server"]));
    let check = |want| check_named("server/src/main.wang", want);
    let leaf = scratch.path("shared/src/Value Source.wang");
    // Replace the directory entry rather than rewriting the incumbent file.
    fs::rename(scratch.path("shared/src/Value Pending.wang"), &leaf).unwrap();
    let checked_new_bytes = check(1);
    assert_eq!(checked_new_bytes["failed"], "server");
    assert!(checked_new_bytes["diagnostics"]["items"].as_array().unwrap().iter().any(|item|
        item["location"]["file"] == "server/src/main.wang" &&
        item["code"] != "E_WORKSPACE_AFFECTED_SOURCE"), "{checked_new_bytes}");
    assert_eq!(fs::read(&leaf).unwrap(), REPLACEMENT.as_bytes());
    fs::rename(scratch.path("shared/src/Value Ready.wang"), &leaf).unwrap();
    assert_eq!(check(0)["checked"], serde_json::json!(["server"]));

    // Keep a harmless write-capable handle open on that exact fixture file.
    // It allows conventional readers; the affected checker must not borrow
    // bytes while a writer can still mutate them. This is the reached import,
    // not the named changed file, so the check exercises compiler ingress.
    const SHARE_READ_WRITE_DELETE: u32 = 7;
    let writer = fs::OpenOptions::new().write(true)
        .share_mode(SHARE_READ_WRITE_DELETE).open(&leaf).unwrap();
    assert_eq!(fs::read(&leaf).unwrap(), RESTORED.as_bytes());
    let refused = check(1);
    drop(writer);
    assert_eq!(refused["checked"], serde_json::json!([]));
    assert_eq!(refused["failed"], "server");
    assert_eq!(refused["diagnostics"]["items"][0]["code"], "E_WORKSPACE_AFFECTED_SOURCE");
    assert_eq!(fs::read(&leaf).unwrap(), RESTORED.as_bytes());
    assert!(fs::read_dir(scratch.path("home")).unwrap().next().is_none());
    assert!(!scratch.path("server/wang.lock").exists());
    assert!(!scratch.path("shared/wang.lock").exists());
}

#[test]
fn stock_affected_check_checks_one_declared_consumer_and_keeps_skip_authority_false() {
    const MARKER: &str = "[workspace]\nrecursive=false\nmembers=['asset-tool','server','shared']\n";
    const PROVIDER: &str = "pub fn Value() -> int32 { return 7; }\n";
    const PROVIDER_BOOL: &str = "pub fn Value() -> bool { return true; }\n";
    const FILES: &[(&str, &str)] = &[
        ("wang.project.toml", MARKER),
        ("asset-tool/wang.toml", "[package]\nname='asset-tool'\nentry='src/main.wang'\n"),
        ("asset-tool/src/main.wang", "fn main() -> int32 { return false; }\n"),
        ("server/wang.toml", concat!(
            "[package]\nname='server'\nentry='src/main.wang'\n",
            "[dependencies]\nshared={local_package={path='../shared',require='^1.0.0'}}\n",
            "[modules]\nallow=['shared']\n",
        )),
        ("server/src/main.wang", "import shared; fn main() -> int32 { return shared.Value(); }\n"),
        ("shared/wang.toml", "[package]\nname='shared'\nversion='1.0.0'\nentry='src/lib.wang'\n"),
        ("shared/src/lib.wang", PROVIDER),
        ("shared/src/Unused.wang", "fn Unused() -> int32 { return 0; }\n"),
        ("shared/wang.lock", "# owned fixture: never interpreted by the explicit local checker\n"),
    ];
    let scratch = Scratch::from_files(FILES);
    let check = |changed: &str, code: i32| {
        let capture = scratch.cli(".", &format!("check . --affected --changed {changed}"), code);
        assert!(capture.stderr.is_empty(), "{:?}", capture.stderr);
        let row: serde_json::Value = serde_json::from_slice(&capture.stdout).unwrap();
        assert_eq!(row["format"], "wang-workspace-affected-check/1");
        assert_eq!(row["ok"], code == 0);
        assert_eq!(row["may_skip_unlisted"], false);
        assert_eq!(row["production_full_gate"], false);
        row
    };
    let refusal = |row: serde_json::Value, code: &str| {
        assert!(row["selection"].is_null());
        assert_eq!(row["checked"], serde_json::json!([]));
        assert_eq!(row["diagnostics"]["items"][0]["code"], code);
    };

    let scope = check("shared/src/lib.wang", 0);
    assert_eq!(scope["selection"]["selection"], "affected");
    assert_eq!(scope["selection"]["ready_batches"], serde_json::json!([["shared"],["server"]]));
    assert_eq!(scope["checked"], serde_json::json!(["shared","server"]));
    assert_eq!(scope["unselected"], serde_json::json!(["asset-tool"]));
    assert_eq!(scope["not_attempted"], serde_json::json!([]));

    let provider = scratch.path("shared/src/lib.wang");
    fs::write(&provider, PROVIDER_BOOL).unwrap();
    let mismatch = check("shared/src/lib.wang", 1);
    assert_eq!(mismatch["checked"], serde_json::json!(["shared"]));
    assert_eq!(mismatch["failed"], "server");
    assert_eq!(mismatch["unselected"], serde_json::json!(["asset-tool"]));
    assert!(mismatch["diagnostics"]["items"].as_array().unwrap().iter().any(|item|
        item["location"]["file"] == "server/src/main.wang" && item["severity"] == "error"), "{mismatch}");
    assert_eq!(fs::read(&provider).unwrap(), PROVIDER_BOOL.as_bytes());
    fs::write(&provider, PROVIDER).unwrap();

    let full = check("wang.project.toml", 1);
    assert_eq!(full["selection"]["selection"], "full");
    assert_eq!(full["failed"], "asset-tool");
    assert_eq!(full["unselected"], serde_json::json!([]));
    assert_eq!(full["checked"], serde_json::json!([]));
    assert_eq!(full["not_attempted"], serde_json::json!(["shared","server"]));

    refusal(check("shared/src/Unused.wang", 1), "E_WORKSPACE_AFFECTED_UNCONSUMED");
    fs::remove_file(scratch.path("shared/src/Unused.wang")).unwrap();
    refusal(check("shared/src/Unused.wang", 1), "E_WORKSPACE_AFFECTED_PATH");
    refusal(check("shared/wang.lock", 1), "E_WORKSPACE_AFFECTED_CONFIG");

    let conflict = scratch.cli(".", "check . --affected --changed shared/src/lib.wang --workspace-member shared", 2);
    assert!(conflict.stdout.is_empty());
    assert!(String::from_utf8_lossy(&conflict.stderr).contains("--workspace-member"));
    for (path, text) in FILES.iter().filter(|(path, _)| *path != "shared/src/Unused.wang") {
        assert_eq!(fs::read(scratch.path(path)).unwrap(), text.as_bytes());
    }
    assert_eq!(fs::read_dir(scratch.path("home")).unwrap().count(), 0);
}

#[test]
fn stock_two_input_payload_families_keep_nominal_owners() {
    use object::{Architecture, Object, ObjectSymbol, SymbolScope};

    const MAIN: &str = r#"
        import "Motion.wang" as motion;
        import "Action.wang" as action;
        import "Mix.wang" as mix;
        fn main() {
            Io.Println(mix.Mix(motion.Motion.Speed(19), action.Action.Fire(23)));
        }
    "#;
    const ACTION: &str = "pub enum Action { Idle(), Fire(int32) }\n";
    const FILES: &[(&str, &str)] = &[
        ("wang.toml", "[package]\nname='demo'\nentry='demo.wang'\n[modules]\nallow=['Io']\n"),
        ("demo.wang", MAIN),
        ("Motion.wang", "pub enum Motion { Idle(), Speed(int32) }\n"),
        ("Action.wang", ACTION),
        ("Other.wang", ACTION),
        ("Mix.wang", r#"
            import "Motion.wang" as motion;
            import "Action.wang" as action;
            pub fn Mix(state: motion.Motion, event: action.Action) -> int32 {
                let left = match (state) {
                    motion.Motion.Idle() => 0 as int32,
                    motion.Motion.Speed(value) => value,
                };
                let right = match (event) {
                    action.Action.Idle() => 0 as int32,
                    action.Action.Fire(value) => value,
                };
                return left + right;
            }
        "#),
    ];
    const BUILD: &str = "build-bin demo.wang --no-plugins -o native";
    let scratch = Scratch::from_files(FILES);
    let source = scratch.cli(".", "run demo.wang", 0);
    assert_eq!(source.stdout, b"42\n");
    assert!(source.stderr.is_empty());

    let build = scratch.cli(".", BUILD, 0);
    assert!(build.stderr.is_empty());
    let image = scratch.path("native/demo.exe");
    let paths = [image.clone(), scratch.path("native/demo.obj"), scratch.path("native/wang.pack.json")];
    let artifacts = paths.each_ref().map(|path| {
        let len = fs::metadata(path).unwrap().len();
        assert!((1..=2 * 1024 * 1024).contains(&len), "unexpected fixture artifact size: {len}");
        fs::read(path).unwrap()
    });
    let pack: serde_json::Value = serde_json::from_slice(&artifacts[2]).unwrap();
    assert_eq!(pack["target"], "bin-aot");
    assert!(pack["retention"]["pe_runtime"].is_object());
    let pe = object::File::parse(artifacts[0].as_slice()).unwrap();
    assert_eq!(pe.format(), object::BinaryFormat::Pe);
    assert_eq!(pe.architecture(), Architecture::X86_64);
    assert!(pe.exports().unwrap().collect::<Result<Vec<_>, _>>().unwrap().is_empty());
    let coff = object::File::parse(artifacts[1].as_slice()).unwrap();
    let mix = coff.symbols().find(|symbol| symbol.name().is_ok_and(|name| name.ends_with("__Mix")))
        .expect("eligible checked reducer has a native body");
    assert_eq!(mix.scope(), SymbolScope::Compilation);
    let native = scratch.capture(&image, &scratch.path("temp"), "", 0);
    assert_eq!(native.stdout, source.stdout);
    assert_eq!(native.stderr, source.stderr);

    // The first source has two valid-looking operands but imports only
    // the wrong Action owner. The second sees both real owners, but tries
    // to put a different nominal Action in the exact same kind of slot.
    let missing = MAIN.replace("import \"Action.wang\" as action;", "import \"Other.wang\" as action;");
    let wrong = MAIN
        .replace("import \"Mix.wang\" as mix;", "import \"Mix.wang\" as mix; import \"Other.wang\" as other;")
        .replace("action.Action.Fire(23)", "other.Action.Fire(23)");
    assert_ne!(missing, MAIN);
    assert_ne!(wrong, MAIN);
    let main = scratch.path("demo.wang");
    for (input, reason) in [
        (missing, "caller must directly see each"),
        (wrong, "named payload enum declarations are different"),
    ] {
        fs::write(&main, input).unwrap();
        let result = scratch.cli(".", BUILD, 1);
        assert!(result.stdout.is_empty(), "an invalid program escaped preflight");
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains("E_PAYLOAD_ENUM_CONTEXT") && error.contains(reason), "{error}");
        for (path, before) in paths.iter().zip(&artifacts) {
            assert_eq!(&fs::read(path).unwrap(), before);
        }
    }
    fs::write(&main, MAIN).unwrap();
    assert!(!scratch.path("wang.lock").exists());
    assert!(fs::read_dir(scratch.path("home")).unwrap().next().is_none());
}

#[test]
fn stock_explicit_packed_bool_and_uint32_option_fields_match_native() {
    const SOURCE: &str = r#"
class Rule {
    toggle: Option<bool>;
    target: Option<uint32>;
}

fn Toggle(rule: Rule) -> int32 {
    return match (rule.toggle) {
        Option.None() => 0,
        Option.Some(value) if (value) => 2,
        Option.Some(_) => 1,
    };
}

fn Target(rule: Rule) -> uint32 {
    return match (rule.target) {
        Option.Some(value) => value,
        Option.None() => 19 as uint32,
    };
}

fn main() {
    let rule = new Rule { toggle: Option.None(), target: Option.Some(4294967295) };
    let alias = rule;
    Io.Println(Toggle(rule));
    Io.Println(Target(rule));
    alias.toggle = Option.Some(false);
    Io.Println(Toggle(rule));
    alias.toggle = Option.Some(true);
    Io.Println(Toggle(rule));
    alias.target = Option.None();
    Io.Println(Target(rule));
    alias.target = Option.Some(0);
    Io.Println(Target(rule));
    alias.target = Option.Some(4294967295);
    Io.Println(Target(rule));
}
"#;
    const FILES: &[(&str, &str)] = &[
        ("wang.toml", "[package]\nname='demo'\nentry='demo.wang'\n[modules]\nallow=['Io']\n"),
        ("demo.wang", SOURCE),
    ];
    const BUILD: &str = "build-bin demo.wang --no-plugins -o native";
    let fixture = Scratch::from_files(FILES);
    let interpreted = fixture.cli(".", "run demo.wang", 0);
    assert_eq!(interpreted.stdout, b"0\n4294967295\n1\n2\n19\n0\n4294967295\n");
    assert!(interpreted.stderr.is_empty());

    let built = fixture.cli(".", BUILD, 0);
    assert!(built.stderr.is_empty());
    let image = fixture.path("native/demo.exe");
    let paths = [image.clone(), fixture.path("native/demo.obj"), fixture.path("native/wang.pack.json")];
    let artifacts = paths.each_ref().map(|path| {
        let size = fs::metadata(path).unwrap().len();
        assert!((1..=2 * 1024 * 1024).contains(&size), "unexpected fixture artifact size: {size}");
        fs::read(path).unwrap()
    });
    assert!(artifacts[0].starts_with(b"MZ"));
    let info: serde_json::Value = serde_json::from_slice(&artifacts[2]).unwrap();
    assert_eq!(info["target"], "bin-aot");
    assert!(info["retention"]["pe_runtime"].is_object());
    let native = fixture.capture(&image, &fixture.path("temp"), "", 0);
    assert_eq!(native.stdout, interpreted.stdout);
    assert_eq!(native.stderr, interpreted.stderr);

    let source = fixture.path("demo.wang");
    for (bad, diagnostic) in [
        (SOURCE.replace("target: Option<uint32>;", "target: Option<uint64>;"), "E_OPTION_CONTEXT"),
        (SOURCE.replace("toggle: Option.None(), ", ""), "missing field `toggle`"),
    ] {
        assert_ne!(bad, SOURCE);
        fs::write(&source, bad).unwrap();
        let refused = fixture.cli(".", BUILD, 1);
        assert!(refused.stdout.is_empty());
        assert!(String::from_utf8_lossy(&refused.stderr).contains(diagnostic), "{:?}", refused.stderr);
        for (path, original) in paths.iter().zip(&artifacts) {
            assert_eq!(&fs::read(path).unwrap(), original);
        }
    }
    fs::write(&source, SOURCE).unwrap();
    assert!(!fixture.path("wang.lock").exists());
    assert!(fs::read_dir(fixture.path("home")).unwrap().next().is_none());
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
    assert!(denied["file"].as_str().unwrap().replace('\\', "/").ends_with("/libs/workbench/src/Lib.wang"));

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
fn stock_explicit_workspace_requires_compatible_local_member_versions() {
    let fixture = Scratch::new();
    let workbench = fixture.path("libs/workbench/wang.toml");
    let tuning = fixture.path("libs/tuning/wang.toml");
    let workbench_original = fs::read_to_string(&workbench).unwrap();
    let tuning_original = fs::read_to_string(&tuning).unwrap();
    let edge = "tuning = { path = \"../tuning\" }";
    let pin = "tuning = { local_package = { path = \"../tuning\", require = \"^1.2.0\" } }";
    let pinned = workbench_original.replace(edge, pin);
    assert_ne!(pinned, workbench_original);
    fs::write(&workbench, &pinned).unwrap();
    let compatible = tuning_original.replace("[package]", "[package]\nversion = \"1.3.0\"");
    assert_ne!(compatible, tuning_original);
    fs::write(&tuning, &compatible).unwrap();

    let plan = fixture.cli(".", "workspace-plan . --profile offline", 0);
    let plan: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
    assert_eq!(plan["format"], "wang-workspace-plan/1");
    let members = plan["plan"]["members"].as_array().unwrap();
    let work = members.iter().find(|member| member["path"] == "libs/workbench").unwrap();
    assert_eq!(work["dependencies"]["tuning"], "libs/tuning");

    const RUN: &str = "run . --workspace-member=apps/demo --profile=offline --error-format=json";
    let pass = fixture.cli(".", RUN, 0);
    assert_eq!(pass.stdout, b"42\n");
    assert!(pass.stderr.is_empty());

    fs::write(&tuning, compatible.replace("1.3.0", "2.0.0")).unwrap();
    // A source parse error is intentionally ready, but the graph must
    // refuse the incompatible version before opening dependency sources.
    let library = fixture.path("libs/tuning/src/Lib.wang");
    let library_original = fs::read(&library).unwrap();
    fs::write(&library, b"invalid @ source").unwrap();
    let deny = only_error(&fixture.cli(".", RUN, 1));
    assert_eq!(deny["code"], "E_WORKSPACE_LOCAL_VERSION", "{deny}");
    let why = deny["message"].as_str().unwrap();
    for detail in ["member=libs/workbench", "target=libs/tuning", "actual=2.0.0"] {
        assert!(why.contains(detail), "{deny}");
    }
    fs::write(&library, library_original).unwrap();

    fs::write(&tuning, &tuning_original).unwrap();
    let missing = only_error(&fixture.cli(".", RUN, 1));
    assert_eq!(missing["code"], "E_WORKSPACE_LOCAL_VERSION", "{missing}");
    assert!(missing["message"].as_str().unwrap().contains("actual=missing or invalid"), "{missing}");
    fs::write(&tuning, &compatible).unwrap();

    let ordinary = only_error(&fixture.cli(".", "run apps/demo --profile=offline --error-format=json", 1));
    assert_eq!(ordinary["code"], "E_WORKSPACE_LOCAL_SCOPE", "{ordinary}");

    // A transitive selector must not decay to the legacy path/get graph.
    let get = fixture.cli(".", "get apps/demo", 1);
    assert!(get.stdout.is_empty(), "legacy get published a partial graph");
    let message = std::str::from_utf8(&get.stderr).unwrap();
    assert!(message.contains("E_WORKSPACE_LOCAL_SCOPE"), "{message}");

    fs::write(&workbench, pinned.replace("tuning = { local_package", "tuning = { path = \"../tuning\", local_package")).unwrap();
    let mixed = fixture.cli(".", "workspace-plan . --profile offline", 1);
    let mixed: serde_json::Value = serde_json::from_slice(&mixed.stdout).unwrap();
    assert_eq!(mixed["diagnostics"][0]["code"], "E_WORKSPACE_PLAN_SELECTOR");
    for root in ["", "apps/demo", "libs/workbench", "libs/tuning"] {
        assert!(!fixture.path(root).join("wang.lock").exists(), "{root} acquired a lock");
    }
}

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
    ("src/root.test.wang", "import nested;\n@Test fn root_case() { AssertEq(nested.answer(), 42); }\n"),
    ("nested/wang.toml", "[package]\nname='nested'\nentry='src/lib.wang'\n"),
    ("nested/src/lib.wang", "pub fn answer() -> int { return 42; }\n@Test fn imported_not_a_root_case() { Assert(false); }\n"),
    ("nested/src/nested.test.wang", "@Test fn nested_case() { Assert(true); }\n"),
    ("sibling/wang.toml", "[package]\nname='sibling'\nentry='src/sibling.test.wang'\n"),
    ("sibling/src/sibling.test.wang", "@Test fn unselected_sibling() { Assert(false); }\n"),
    ("sibling/hidden/wang.toml", "not a valid manifest; existence alone is an undeclared boundary"),
];

#[test]
fn stock_plain_bool_main_status_matches_plugin_free_native() {
    const FILES: &[(&str, &str)] = &[
        ("wang.toml", "[package]\nname='demo'\nentry='demo.wang'\n[modules]\nallow=['Os']\n"),
        ("demo.wang", "fn main() -> bool { return Os.Args().Len() == 1; }\n"),
        ("erased/wang.toml", "[package]\nname='erased'\nentry='main.wang'\n"),
        ("erased/main.wang", "fn main() -> any { return true; }\n"),
    ];
    let fixture = Scratch::from_files(FILES);
    let built = fixture.cli(".", "build-bin demo.wang --no-plugins -o native", 0);
    assert!(built.stderr.is_empty());
    let image = fixture.path("native/demo.exe");
    let size = fs::metadata(&image).unwrap().len();
    assert!((1..=2 * 1024 * 1024).contains(&size));
    assert!(fs::read(&image).unwrap().starts_with(b"MZ"));

    for (source_args, native_args, code) in [
        ("run demo.wang", "", 0),
        ("run demo.wang -- true", "true", 1),
    ] {
        let vm = fixture.cli(".", source_args, code);
        let pe = fixture.capture(&image, &fixture.path("temp"), native_args, code);
        assert!(vm.stdout.is_empty() && vm.stderr.is_empty());
        assert!(pe.stdout.is_empty() && pe.stderr.is_empty());
    }
    let erased = fixture.cli("erased", "run .", 0);
    assert!(erased.stdout.is_empty() && erased.stderr.is_empty());
    assert!(!fixture.path("erased/wang.lock").exists());
    assert!(!fixture.path("wang.lock").exists());
    assert!(fs::read_dir(fixture.path("home")).unwrap().next().is_none());
}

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

const MEMBER_CHECK_FILES: &[(&str, &str)] = &[
    ("wang.project.toml", "[workspace]\nrecursive=false\nmembers=['apps/server','apps/broken','libs/shared','apps/client']\n"),
    ("apps/client/wang.toml", "[package]\nname='client'\nentry='src/main.wang'\n[dependencies]\nshared={path='../../libs/shared'}\n[modules.profiles.client]\nallow=['shared']\n[modules.profiles.without_shared]\nallow=[]\n"),
    ("apps/client/src/main.wang", "import shared;\nfn main() -> int32 { return shared.answer(); }\n"),
    ("apps/server/wang.toml", "[package]\nname='server'\nentry='src/main.wang'\n[dependencies]\nshared={path='../../libs/shared'}\n[modules.profiles.server]\nallow=['shared']\n"),
    ("apps/server/src/main.wang", "import shared;\nfn main() -> int32 { return shared.answer() + 1; }\n"),
    ("libs/shared/wang.toml", "[package]\nname='shared'\nentry='src/lib.wang'\n"),
    ("libs/shared/src/lib.wang", "import \"detail.wang\";\npub fn answer() -> int32 { return detail.value(); }\n"),
    ("libs/shared/src/detail.wang", "pub fn value() -> int32 { return 42; }\n"),
    ("apps/broken/wang.toml", "[package]\nname='broken'\nentry='src/main.wang'\n"),
    ("apps/broken/src/main.wang", "fn deliberately_broken( {\n"),
    ("apps/unlisted/wang.toml", "[package]\nname='unlisted'\nentry='src/main.wang'\n"),
    ("apps/unlisted/src/main.wang", "fn main() {}\n"),
];

#[test]
fn stock_check_workspace_member_uses_selected_entry_and_profile_without_reading_other_source() {
    use serde_json::{json, Value};
    let scratch = Scratch::from_files(MEMBER_CHECK_FILES);
    let check_json = |tail: &str, exit| -> Value {
        let run = scratch.cli(".", tail, exit);
        assert!(run.stderr.is_empty(), "{:?}", run.stderr);
        serde_json::from_slice(&run.stdout).unwrap()
    };

    // The unrelated single input cannot be opened by either positive check.
    // Its manifest remains valid; direct selection below reaches its parser.
    use std::os::windows::fs::OpenOptionsExt;
    let unrelated = fs::OpenOptions::new().read(true).share_mode(0)
        .open(scratch.path("apps/broken/src/main.wang")).unwrap();
    // These profiles are deliberately not declared in the other members.
    let client = check_json("check . --workspace-member=apps/client --profile=client --json", 0);
    assert_eq!(client["format"], "wang-check/1");
    assert_eq!(client["ok"], true);
    assert_eq!(client["modules"], 3);
    assert_eq!(client["functions"], 3);
    assert_eq!(client["diagnostics"], json!([]));
    // The manifest is structurally valid but its io edge is not an
    // unambiguous local dependency for the client. The server is unrelated.
    let client_manifest = scratch.path("apps/client/wang.toml");
    let client_entry = scratch.path("apps/client/src/main.wang");
    let saved_manifest = fs::read(&client_manifest).unwrap();
    let saved_entry = fs::read(&client_entry).unwrap();
    fs::write(&client_manifest, "[package]\nname='client'\nentry='src/main.wang'\n[dependencies]\nio={path='../../libs/shared'}\n[modules.profiles.client]\nallow=['io']\n").unwrap();
    fs::write(&client_entry, "import io;\nfn main() -> int32 { return 0; }\n").unwrap();
    let server = scratch.cli(".", "check . --workspace-member=apps/server --profile=server", 0);
    assert!(server.stderr.is_empty());
    assert_eq!(server.stdout, b"ok: 3 module(s), 3 function(s), 0 struct(s)\n");
    let client_unreadable = fs::OpenOptions::new().read(true).share_mode(0).open(&client_entry).unwrap();
    let collision = check_json("check . --workspace-member=apps/client --profile=client --json", 1);
    assert_eq!(collision["diagnostics"][0]["code"], "E_WORKSPACE_CHECK_ALIAS");
    drop(client_unreadable);
    fs::write(&client_manifest, saved_manifest).unwrap();
    fs::write(&client_entry, saved_entry).unwrap();
    drop(unrelated);

    let shared_entry = scratch.path("libs/shared/src/lib.wang");
    let saved_shared = fs::read(&shared_entry).unwrap();
    assert!(!scratch.path("libs/shared/src/missing").exists());
    fs::write(&shared_entry, "import \"missing/../detail.wang\";\npub fn answer() -> int32 { return detail.value(); }\n").unwrap();
    let parent = check_json("check . --workspace-member=apps/client --profile=client --json", 1);
    assert_eq!(parent["diagnostics"][0]["code"], "E_WORKSPACE_CHECK_OWNER");
    fs::write(&shared_entry, saved_shared).unwrap();

    let broken = check_json("check . --workspace-member=apps/broken --json", 1);
    assert_eq!(broken["ok"], false);
    assert!(!broken["diagnostics"].as_array().unwrap().is_empty());
    let denied = check_json("check . --workspace-member=apps/client --profile=without_shared --json", 1);
    assert_eq!(denied["diagnostics"][0]["code"], "E_MODULE_DENIED");

    let wrong_case = check_json("check . --workspace-member=apps/Client --json", 1);
    assert_eq!(wrong_case["diagnostics"][0]["code"], "E_WORKSPACE_CHECK_MEMBER");
    let unlisted = scratch.cli(".", "check . --workspace-member=apps/unlisted --error-format=json", 1);
    assert!(unlisted.stdout.is_empty());
    let unlisted_doc: Value = serde_json::from_slice(&unlisted.stderr).unwrap();
    assert_eq!(unlisted_doc["code"], "E_WORKSPACE_CHECK_MEMBER");
    let invalid = scratch.cli(".", "check . --workspace-member=apps/client --all", 2);
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("--workspace-member"));

    // Selection excludes unrelated bodies, not the manifest graph needed
    // to admit owners and edges. Damage only this fixture's declaration.
    fs::write(scratch.path("apps/broken/wang.toml"), "[package").unwrap();
    let bad_graph = check_json("check . --workspace-member=apps/client --profile=client --json", 1);
    assert_eq!(bad_graph["diagnostics"][0]["code"], "E_WORKSPACE_PLAN_MANIFEST");

    for path in ["wang.lock", "apps/client/wang.lock", "apps/server/wang.lock", "libs/shared/wang.lock", "build"] {
        assert!(!scratch.path(path).exists(), "unexpected side effect: {path}");
    }
    for leaf in ["home", "temp"] {
        assert!(fs::read_dir(scratch.path(leaf)).unwrap().next().is_none());
    }
}
