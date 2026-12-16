//! Exercise real checked filesystem and watch entry points, not CLI flag parsing.
use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
use wang_core::{
    driver::{build_project, build_project_cached, SourceWatchError, SourceWatchSession},
    loader::ParseCache,
    manifest::Project,
    BufferHost, Build, Diagnostic, Vm,
};

const CONFIG: &str = r#"
[package]
name = "profilecheck"
entry = "main.wang"
[dependencies]
helper = { path = "./helper" }
[modules]
allow = ["helper", "Math", "Io", "Time"]
[modules.profiles.checked]
allow = ["helper", "Math", "Io"]
[modules.profiles.no_console]
allow = ["helper", "Math"]
"#;
const SOURCE: &str = "import helper as numbers; fn main() { Io.Println(numbers.value()); }";

struct Probe(PathBuf);

impl Probe {
    fn new() -> Self {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..32 {
            let path = std::env::temp_dir().join(format!(
                "wang-selected-profile-{}-{}",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => {
                    let probe = Self(path);
                    fs::create_dir(probe.0.join("helper")).unwrap();
                    probe.write("wang.toml", CONFIG);
                    probe.write("main.wang", SOURCE);
                    // The dependency has a base policy and no profile called "checked".
                    probe.write(
                        "helper/wang.toml",
                        "[package]\nname = 'helper'\nentry = 'value.wang'\n[modules]\nallow = ['Math']\n",
                    );
                    probe.write(
                        "helper/value.wang",
                        "pub fn value() -> int { return Math.Iabs(-17); }",
                    );
                    return probe;
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create isolated profile test directory: {error}"),
            }
        }
        panic!("no free isolated profile test directory");
    }

    fn write(&self, item: &str, body: &str) {
        fs::write(self.0.join(item), body).unwrap();
    }

    fn project(&self) -> Project {
        Project::discover(&self.0).unwrap()
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        for item in [
            "wang.lock",
            "wang.toml",
            "main.wang",
            "helper/value.wang",
            "helper/wang.toml",
        ] {
            let _ = fs::remove_file(self.0.join(item));
        }
        let _ = fs::remove_dir(self.0.join("helper"));
        let _ = fs::remove_dir(&self.0);
    }
}

fn output(build: Build) -> String {
    let mut vm = Vm::new(BufferHost::new());
    vm.set_allowed_modules(build.allowed_modules.as_ref());
    vm.load(build.program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    vm.host().take_out()
}

fn expect_unknown(diagnostics: Vec<Diagnostic>, requested: &str, available: &str) {
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("{diagnostics:?}")
    };
    assert_eq!(diagnostic.code.as_deref(), Some("E_MODULE_PROFILE"));
    assert_eq!(
        diagnostic.message,
        format!("unknown module profile \x60{requested}\x60; available profiles: {available}")
    );
    assert!(
        diagnostic.file.is_none(),
        "no source file should have been read"
    );
}

#[test]
fn missing_selected_module_profile_stops_before_lock_source_and_cache_io() {
    let probe = Probe::new();
    let project = probe.project();
    probe.write("wang.lock", "incomplete = [");
    fs::remove_file(probe.0.join("main.wang")).unwrap();

    let available = "checked, no_console";
    expect_unknown(
        build_project(&project, Some("typo")).err().unwrap(),
        "typo",
        available,
    );
    let mut cache = ParseCache::default();
    let initial = cache.stats();
    expect_unknown(
        build_project_cached(&project, Some("typo"), &mut cache)
            .err()
            .unwrap(),
        "typo",
        available,
    );
    assert_eq!(cache.stats(), initial);

    let mut watch = SourceWatchSession::local_only();
    let initial_parse = watch.parse_stats();
    let initial_check = watch.check_stats();
    expect_unknown(
        watch.build_project(&project, Some("typo")).err().unwrap(),
        "typo",
        available,
    );
    assert_eq!(watch.parse_stats(), initial_parse);
    assert_eq!(watch.check_stats(), initial_check);

    // With a real profile, the same invalid workspace reaches lock admission.
    let ordinary = build_project(&project, Some("checked")).err().unwrap();
    assert_eq!(
        ordinary[0].code.as_deref(),
        Some("E_PACKAGE_LOCK"),
        "{ordinary:?}"
    );
}

#[test]
fn declared_module_profile_keeps_dependency_inheritance_and_omitted_default() {
    let probe = Probe::new();
    let project = probe.project();
    let restricted = build_project(&project, Some("checked")).unwrap();
    assert_eq!(
        restricted.allowed_modules,
        Some(BTreeSet::from([
            "helper".into(),
            "Io".into(),
            "Math".into()
        ])),
    );
    assert_eq!(output(restricted), "17\n");

    let base = build_project(&project, None).unwrap();
    assert!(base.allowed_modules.as_ref().unwrap().contains("Time"));
    assert_eq!(output(base), "17\n");

    let no_console = build_project(&project, Some("no_console")).err().unwrap();
    assert!(
        no_console.iter().any(|error| {
            error.code.as_deref() == Some("E_MODULE_DENIED") && error.message.contains("Io")
        }),
        "{no_console:?}"
    );
}

#[test]
fn watch_refuses_a_removed_profile_without_parsing_or_reusing_and_recovers_explicitly() {
    let probe = Probe::new();
    let mut watch = SourceWatchSession::local_only();
    let approved = watch.build_path(&probe.0, Some("checked")).unwrap();
    let initial_parse = watch.parse_stats();
    let initial_check = watch.check_stats();

    let renamed = CONFIG.replace("[modules.profiles.checked]", "[modules.profiles.renamed]");
    probe.write("wang.toml", &renamed);
    probe.write(
        "main.wang",
        r#"import helper; fn main() { Io.Println(helper.value() + 1); }"#,
    );
    let current = probe.project();
    expect_unknown(
        watch
            .build_project(&current, Some("checked"))
            .err()
            .unwrap(),
        "checked",
        "no_console, renamed",
    );
    match watch.build_path(&probe.0, Some("checked")).err().unwrap() {
        SourceWatchError::Setup(message) => {
            assert_eq!(message, project_error(&current, "checked"),)
        }
        other => panic!("path watch should preserve its existing setup error: {other:?}"),
    }
    assert_eq!(watch.parse_stats(), initial_parse);
    assert_eq!(watch.check_stats(), initial_check);
    assert_eq!(output(approved), "17\n");

    let repaired = watch.build_project(&current, Some("renamed")).unwrap();
    assert!(!repaired.allowed_modules.as_ref().unwrap().contains("Time"));
    assert_eq!(output(repaired), "18\n");
}

fn project_error(project: &Project, profile: &str) -> String {
    project.validate_profile(Some(profile)).unwrap_err()
}
