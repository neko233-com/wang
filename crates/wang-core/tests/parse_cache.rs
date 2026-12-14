use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use wang_core::driver::{build_project, build_project_cached, Build};
use wang_core::loader::{ParseCache, ParseStats};
use wang_core::manifest::{Manifest, ModuleProfile, Project};
use wang_core::{BufferHost, Vm};

struct Probe(PathBuf);

impl Probe {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let temp = std::env::temp_dir();
        for _ in 0..16 {
            let name = format!(
                "wang-syntax-cache-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let dir = temp.join(name);
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(err) => panic!("create syntax cache fixture: {err}"),
            }
        }
        panic!("could not create exclusive syntax cache fixture");
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn project(&self) -> Project {
        Project {
            root: self.0.clone(),
            entry: self.0.join("main.wang"),
            manifest: Manifest::synthetic("syntax-cache", "main.wang"),
            single_file: true,
        }
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        for file in ["main.wang", "value.wang", "wang.lock"] {
            let _ = fs::remove_file(self.0.join(file));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn output(build: Build) -> String {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(build.program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    vm.host().take_out()
}

#[test]
fn exact_byte_change_reparses_one_module_and_checks_new_interface() {
    let fixture = Probe::new();
    fixture.write(
        "main.wang",
        r#"import "value.wang" as dep; fn main() { Io.Println(dep.get() + 1); }"#,
    );
    fixture.write("value.wang", "pub fn get() -> int { return 1; }");
    let project = fixture.project();
    let mut cache = ParseCache::default();

    let cold = output(build_project(&project, None).unwrap());
    assert_eq!(cold, "2\n");
    assert_eq!(
        output(build_project_cached(&project, None, &mut cache).unwrap()),
        cold
    );
    assert_eq!(cache.stats(), ParseStats { hits: 0, misses: 2 });
    assert_eq!(
        output(build_project_cached(&project, None, &mut cache).unwrap()),
        cold
    );
    assert_eq!(cache.stats(), ParseStats { hits: 2, misses: 2 });

    let path = fixture.0.join("value.wang");
    let stamp = fs::metadata(&path).unwrap().modified().unwrap();
    fixture.write("value.wang", "pub fn get() -> int { return 9; }");
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(stamp))
        .unwrap();
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), stamp);
    assert_eq!(
        output(build_project_cached(&project, None, &mut cache).unwrap()),
        "10\n"
    );
    assert_eq!(cache.stats(), ParseStats { hits: 3, misses: 3 });

    fixture.write(
        "value.wang",
        r#"pub fn get() -> string { return "changed"; }"#,
    );
    assert!(
        build_project_cached(&project, None, &mut cache).is_err(),
        "warm syntax cannot preserve stale interface checks"
    );
}

#[test]
fn warm_syntax_does_not_cache_import_authorization() {
    let fixture = Probe::new();
    fixture.write("main.wang", "import bigint as wide; fn main() {}");
    let mut project = fixture.project();
    project.manifest.modules.allow = [
        "bigint", "Bytes", "List", "Map", "Panic", "ToString", "Assert",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    project
        .manifest
        .modules
        .profiles
        .insert("closed".into(), ModuleProfile::default());
    let mut cache = ParseCache::default();
    assert!(build_project_cached(&project, None, &mut cache).is_ok());
    let errors = build_project_cached(&project, Some("closed"), &mut cache)
        .err()
        .unwrap();
    assert!(errors
        .iter()
        .any(|diag| diag.code.as_deref() == Some("E_MODULE_DENIED")));
    assert_eq!(cache.stats().hits, 1);
}

#[test]
fn entry_limits_and_bad_syntax_do_not_retain_stale_entries() {
    let fixture = Probe::new();
    fixture.write("main.wang", r#"import "value.wang" as dep; fn main() {}"#);
    fixture.write("value.wang", "pub fn get() -> int { return 1; }");
    let project = fixture.project();
    let mut count_bounded = ParseCache::new(1, 1024);
    for _ in 0..2 {
        assert!(build_project_cached(&project, None, &mut count_bounded).is_ok());
    }
    assert_eq!(count_bounded.stats(), ParseStats { hits: 0, misses: 4 });

    let mut byte_bounded = ParseCache::new(10, 36);
    for _ in 0..2 {
        assert!(build_project_cached(&project, None, &mut byte_bounded).is_ok());
    }
    assert_eq!(byte_bounded.stats(), ParseStats { hits: 1, misses: 3 });
    fixture.write("value.wang", "pub fn ?");
    for _ in 0..2 {
        assert!(build_project_cached(&project, None, &mut byte_bounded).is_err());
    }
    assert_eq!(byte_bounded.stats(), ParseStats { hits: 1, misses: 7 });
}

#[test]
fn lock_is_a_watch_input_before_it_exists_and_invalidates_a_warm_build() {
    use wang_core::manifest::resolve_all;

    let fixture = Probe::new();
    fixture.write("main.wang", "fn main() {}");
    let project = fixture.project();
    let mut cache = ParseCache::default();
    let first = build_project_cached(&project, None, &mut cache).unwrap();
    assert!(!first.files.iter().any(|path| path.ends_with("wang.lock")));
    assert!(first
        .watch_paths
        .iter()
        .any(|path| path.ends_with("wang.lock")));
    assert!(first
        .watch_paths
        .iter()
        .any(|path| path.ends_with("wang.toml")));

    for (text, expected) in [
        ("version = 999", "unsupported dependency lock version 999"),
        ("version = [", "invalid dependency lock"),
    ] {
        fixture.write("wang.lock", text);
        let cold = build_project(&project, None).err().unwrap();
        let warm = build_project_cached(&project, None, &mut cache)
            .err()
            .unwrap();
        for error in [&cold[0], &warm[0]] {
            assert_eq!(error.code.as_deref(), Some("E_PACKAGE_LOCK"));
            assert!(error.message.contains(expected), "{:?}", error);
        }
        for update in [false, true] {
            assert!(resolve_all(&project, update)
                .unwrap_err()
                .contains(expected));
            assert_eq!(
                fs::read_to_string(fixture.0.join("wang.lock")).unwrap(),
                text
            );
        }
    }

    fixture.write("wang.lock", "version = 1");
    let recovered = build_project_cached(&project, None, &mut cache).unwrap();
    assert!(recovered
        .files
        .iter()
        .any(|path| path.ends_with("wang.lock")));
    assert!(recovered
        .watch_paths
        .iter()
        .any(|path| path.ends_with("wang.lock")));
    assert_eq!(cache.stats(), ParseStats { hits: 1, misses: 1 });
}
