//! Isolated integration binary: serialize process-local cwd changes and always restore them.
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use wang_core::driver::{build, build_native_source};
use wang_core::manifest::Project;
use wang_core::{BufferHost, Vm};

static CWD: Mutex<()> = Mutex::new(());
const ENTRY: &str = "src/nested/probe.wang";
const MANIFEST: &str = "[package]\nname = 'direct_entry'\nentry = 'src/main.wang'\n";

struct Checkout {
    root: PathBuf,
    saved: PathBuf,
    _guard: MutexGuard<'static, ()>,
}

impl Checkout {
    fn new() -> Self {
        let guard = CWD.lock().unwrap_or_else(|err| err.into_inner());
        let saved = env::current_dir().unwrap();
        let root = (0..64)
            .find_map(|n| {
                let dir =
                    env::temp_dir().join(format!("wang direct entry {}-{n}", std::process::id()));
                match fs::create_dir(&dir) {
                    Ok(()) => Some(dir),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                    Err(e) => panic!("create test checkout: {e}"),
                }
            })
            .expect("exclusive test checkout");
        let checkout = Self {
            root,
            saved,
            _guard: guard,
        };
        fs::create_dir_all(checkout.root.join("src/nested")).unwrap();
        checkout.write("wang.toml", MANIFEST);
        checkout.write("src/main.wang", "fn main() { Io.Println(999); }");
        checkout.write(ENTRY, "fn main() { Io.Println(42); }");
        checkout
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.root.join(name), text).unwrap();
    }

    fn enter(&self, subdir: &str) {
        env::set_current_dir(self.root.join(subdir)).unwrap();
    }
}

impl Drop for Checkout {
    fn drop(&mut self) {
        env::set_current_dir(&self.saved).expect("restore test cwd");
        for file in [
            ENTRY,
            "src/main.wang",
            "src/wang.toml",
            "wang.toml",
            "wang.lock",
            "dep/wang.toml",
            "dep/value.wang",
        ] {
            let _ = fs::remove_file(self.root.join(file));
        }
        for dir in ["src/nested", "src", "dep"] {
            let _ = fs::remove_dir(self.root.join(dir));
        }
        let _ = fs::remove_dir(&self.root);
    }
}

#[test]
fn direct_file_bare_and_nested_paths_keep_the_dependency_and_selected_entry() {
    let checkout = Checkout::new();
    fs::create_dir(checkout.root.join("dep")).unwrap();
    checkout.write(
        "wang.toml",
        &format!("{MANIFEST}[dependencies]\nlocal = {{ path = 'dep' }}\n"),
    );
    checkout.write(
        "dep/wang.toml",
        "[package]\nname = 'local'\nentry = 'value.wang'\n",
    );
    checkout.write("dep/value.wang", "pub fn get() -> int { return 42; }");
    checkout.write(
        ENTRY,
        "import local; fn main() { Io.Println(local.get()); }",
    );
    let absolute = build_native_source(&checkout.root.join(ENTRY), None).unwrap();
    assert_eq!(absolute.build().name, "direct_entry");
    for (dir, relative) in [
        ("src/nested", "probe.wang"),
        ("src", "nested/probe.wang"),
        ("", ENTRY),
    ] {
        checkout.enter(dir);
        let file = Path::new(relative);
        let checked = build_native_source(file, None).unwrap();
        assert_eq!(checked.build().root, absolute.build().root);
        assert_eq!(checked.fingerprint(), absolute.fingerprint());
        let mut vm = Vm::new(BufferHost::new());
        vm.load(build(file).unwrap().program, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), "42\n");
    }
}

#[test]
fn direct_file_package_relative_path_does_not_leave_an_empty_root() {
    let checkout = Checkout::new();
    checkout.enter("");
    let absolute = build_native_source(&checkout.root.join(ENTRY), None).unwrap();
    let relative = build_native_source(Path::new(ENTRY), None).unwrap();
    assert_eq!(relative.build().root, absolute.build().root);
    assert_eq!(relative.fingerprint(), absolute.fingerprint());
    assert_eq!(relative.build().watch_paths, absolute.build().watch_paths);
}

#[test]
fn direct_file_bare_name_obeys_ancestor_module_policy() {
    let checkout = Checkout::new();
    checkout.write(
        "wang.toml",
        &format!("{MANIFEST}[modules]\nallow = ['Math']\n"),
    );
    checkout.enter("src/nested");
    for path in [checkout.root.join(ENTRY), PathBuf::from("probe.wang")] {
        let errors = build(&path).err().expect("module policy must reject Io");
        assert!(
            errors
                .iter()
                .any(|d| d.code.as_deref() == Some("E_MODULE_DENIED") && d.message.contains("Io")),
            "{errors:?}"
        );
    }
}

#[test]
fn direct_file_bare_name_checks_ancestor_lock() {
    let checkout = Checkout::new();
    checkout.write("wang.lock", "version = 999\n");
    checkout.enter("src/nested");
    for path in [checkout.root.join(ENTRY), PathBuf::from("probe.wang")] {
        let errors = build_native_source(&path, None)
            .err()
            .expect("invalid package lock");
        assert_eq!(errors[0].code.as_deref(), Some("E_PACKAGE_LOCK"));
    }
}

#[test]
fn direct_file_invalid_nearer_manifest_never_falls_back() {
    let checkout = Checkout::new();
    checkout.write("src/wang.toml", "[package\n");
    checkout.enter("");
    let error = Project::discover(Path::new(ENTRY))
        .unwrap_err()
        .replace('\\', "/");
    assert!(error.contains("invalid src/wang.toml"), "{error}");
    checkout.enter("src/nested");
    for path in [checkout.root.join(ENTRY), PathBuf::from("probe.wang")] {
        let error = Project::discover(&path).unwrap_err().replace('\\', "/");
        assert!(error.contains("src/wang.toml"), "{error}");
    }
}
