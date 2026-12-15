//! One real CLI target; it checks a disposable tree but never runs Wang code.
#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

const DIRS: [&str; 9] = [
    "app", "app/vendor", "app/vendor/left", "app/vendor/left/rules",
    "app/vendor/right", "app/vendor/addon", "outside", "home", "home/temp",
];
const FILES: [&str; 15] = [
    "app/wang.toml", "app/wang.lock", "app/main.wang", "app/minstd.wang",
    "app/vendor/left/wang.toml", "app/vendor/left/main.wang",
    "app/vendor/left/rules/wang.toml", "app/vendor/left/rules/main.wang",
    "app/vendor/right/wang.toml", "app/vendor/right/main.wang", "app/vendor/right/wang.lock",
    "app/vendor/addon/wang.toml", "app/vendor/addon/main.wang",
    "outside/wang.toml", "outside/main.wang",
];
const LOCK: &str = "version = 1\n";
const RIGHT_LOCK: &str = "version = 1\n# independent selection\n";
const ROOT_DEPS: &str = "[dependencies]\nleft={path='vendor/left'}\nright={path='vendor/right'}\n";
const IMPORTS: &str = "import left as terrain;\nimport right;\nimport \"minstd.wang\" as weights;\nimport minstd as rng;\n";

struct Tree(PathBuf);

impl Drop for Tree {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("owned portable graph fixture retained at {}", self.0.display());
            return;
        }
        let Ok(temp) = std::env::temp_dir().canonicalize() else { return };
        if !self.0.canonicalize().is_ok_and(|p| p.parent() == Some(temp.as_path())) { return; }
        for file in FILES { let _ = fs::remove_file(self.0.join(file)); }
        for dir in DIRS.into_iter().rev() { let _ = fs::remove_dir(self.0.join(dir)); }
        let _ = fs::remove_dir(&self.0);
    }
}

impl Tree {
    fn new() -> Self {
        let this = Self(support::exclusive_temp_dir("portable-graph"));
        for dir in DIRS { fs::create_dir(this.0.join(dir)).unwrap(); }
        fs::write(this.0.join("app/wang.lock"), LOCK).unwrap();
        fs::write(this.0.join("app/vendor/right/wang.lock"), RIGHT_LOCK).unwrap();
        fs::write(this.0.join("app/minstd.wang"), "pub fn bonus() -> int64 { return 4; }\n").unwrap();
        this.package("app/vendor/left", "theme", "[dependencies]\nrules={path='rules'}\n",
            "import rules;\npub fn weight() -> int64 { return rules.weight(); }\n");
        this.package("app/vendor/left/rules", "rules", "",
            "pub fn weight() -> int64 { return 3; }\n");
        this.package("app/vendor/right", "theme", "",
            "pub fn weight() -> int64 { return 9; }\n");
        this.package("app/vendor/addon", "extra", "",
            "pub fn weight() -> int64 { return 7; }\n");
        this.package("outside", "outside", "",
            "pub fn weight() -> int64 { return 13; }\n");
        this.revision("", "", "");
        this
    }

    fn package(&self, dir: &str, name: &str, deps: &str, source: &str) {
        let dir = self.0.join(dir);
        fs::write(dir.join("wang.toml"), format!(
            "[package]\nname='{name}'\nversion='0.1.0'\nentry='main.wang'\n{deps}"
        )).unwrap();
        fs::write(dir.join("main.wang"), source).unwrap();
    }

    fn revision(&self, extra_dep: &str, extra_import: &str, extra_value: &str) {
        self.package("app", "terrain-tool", &format!("{ROOT_DEPS}{extra_dep}"),
            &format!("{extra_import}{IMPORTS}fn main() {{\n\
                let seed: int64 = terrain.weight() + right.weight() + weights.bonus(){extra_value};\n\
                Io.Println(rng.step(seed));\n}}\n"));
    }

    /// Check the known private tree as well as detecting unexpected new entries.
    fn snapshot(&self) -> BTreeMap<String, Option<Vec<u8>>> {
        let mut result = BTreeMap::new();
        for dir in std::iter::once("").chain(DIRS) {
            for entry in fs::read_dir(self.0.join(dir)).unwrap() {
                let entry = entry.unwrap();
                let name = entry.file_name().into_string().unwrap();
                let key = if dir.is_empty() { name } else { format!("{dir}/{name}") };
                let kind = entry.file_type().unwrap();
                let value = if kind.is_dir() {
                    assert!(DIRS.contains(&key.as_str()), "unexpected directory {key}");
                    None
                } else {
                    assert!(kind.is_file() && FILES.contains(&key.as_str()), "unexpected file {key}");
                    Some(fs::read(entry.path()).unwrap())
                };
                assert!(result.insert(key, value).is_none());
            }
        }
        result
    }

    fn query(&self, tail: &str, expected_rc: i32) -> Vec<u8> {
        let before = self.snapshot();
        let home = self.0.join("home");
        let system = std::env::var_os("SystemRoot").unwrap();
        let mut vars = BTreeMap::<&str, OsString>::new();
        for key in ["HOME", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "WANG_HOME"] {
            vars.insert(key, home.clone().into());
        }
        for key in ["TEMP", "TMP"] { vars.insert(key, home.join("temp").into()); }
        vars.insert("PATH", "".into());
        vars.insert("SYSTEMROOT", system.clone());
        vars.insert("WINDIR", system);
        vars.insert("GIT_ALLOW_PROTOCOL", "none".into());
        let mut block = Vec::new();
        for (key, value) in vars {
            block.extend(key.encode_utf16());
            block.push(u16::from(b'='));
            block.extend(value.encode_wide());
            block.push(0);
        }
        block.push(0);

        let mut image = windows_job::Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
        let app = self.0.join("app");
        image.cwd = Some(&app);
        image.tail = tail;
        image.environment = Some(&block);
        let result = image.capture(Some(Duration::from_secs(15))).unwrap();
        assert!(result.issues.is_empty(), "{:?}", result.issues);
        assert_eq!(result.status.as_ref().and_then(|s| s.code()), Some(expected_rc));
        assert!(result.stderr.is_empty(), "{}", String::from_utf8_lossy(&result.stderr));
        assert_eq!(std::str::from_utf8(&result.stdout).unwrap().lines().count(), 1);
        assert_eq!(self.snapshot(), before);
        result.stdout
    }
}

fn digest(text: &str) -> String { format!("{:x}", Sha256::digest(text.as_bytes())) }
fn local(root: &str, file: &str) -> Value { json!({"kind":"local","root":root,"file":file}) }
fn main_at(root: &str) -> Value { local(root, "main.wang") }

fn expected(added: bool) -> Value {
    let app = main_at(".");
    let local_minstd = local(".", "minstd.wang");
    let minstd = json!({"kind":"embedded","file":"minstd.wang"});
    let left = main_at("vendor/left");
    let right = main_at("vendor/right");
    let rules = main_at("vendor/left/rules");
    let addon = main_at("vendor/addon");
    let package = |root: &str, name: &str, lock: Option<&str>| json!({
        "root":root,"name":name,"version":"0.1.0","lock_sha256":lock.map(digest),
    });
    let alias = |name: &str, kind: &str, to: &Value| json!({"alias":name,"kind":kind,"target":to});
    let edge = |from: &Value, name: &str, to: &Value| json!({"from":from,"declared":name,"to":to});
    let module = |identity: &Value, imports: Vec<Value>| json!({"identity":identity,"imports":imports});

    let mut packages = vec![package(".", "terrain-tool", Some(LOCK))];
    let mut app_imports = Vec::new();
    let mut edges = Vec::new();
    if added {
        packages.push(package("vendor/addon", "extra", None));
        app_imports.push(alias("addon", "package", &addon));
        edges.push(edge(&app, "addon", &addon));
    }
    packages.extend([
        package("vendor/left", "theme", None),
        package("vendor/left/rules", "rules", None),
        package("vendor/right", "theme", Some(RIGHT_LOCK)),
    ]);
    app_imports.extend([
        alias("right", "package", &right), alias("rng", "package", &minstd),
        alias("terrain", "package", &left), alias("weights", "relative", &local_minstd),
    ]);
    let mut modules = vec![module(&app, app_imports), module(&local_minstd, vec![])];
    if added { modules.push(module(&addon, vec![])); }
    modules.extend([
        module(&left, vec![alias("rules", "package", &rules)]),
        module(&rules, vec![]), module(&right, vec![]), module(&minstd, vec![]),
    ]);
    edges.extend([
        edge(&app, "left", &left), edge(&app, "minstd", &minstd),
        edge(&app, "right", &right), edge(&left, "rules", &rules),
    ]);
    json!({"format":"wang-package-graph/portable-1","ok":true,"diagnostics":[],
        "graph":{"entry":app,"packages":packages,"modules":modules,"package_edges":edges}})
}

#[test]
fn portable_package_graph_survives_relocation_and_an_earlier_dependency() {
    let first = Tree::new();
    let second = Tree::new();
    assert_ne!(first.0, second.0);
    assert_eq!(first.snapshot(), second.snapshot());
    let query = "package-graph . --portable --json";
    let before = first.query(query, 0);
    assert_eq!(serde_json::from_slice::<Value>(&before).unwrap(), expected(false));
    assert_eq!(second.query(query, 0), before);
    second.revision("addon={path='vendor/addon'}\n", "import addon;\n", " + addon.weight()");
    let after = second.query(query, 0);
    assert_eq!(serde_json::from_slice::<Value>(&after).unwrap(), expected(true));
}

#[test]
fn portable_package_graph_refuses_a_path_outside_the_selected_root() {
    let tree = Tree::new();
    tree.revision("outside={path='../outside'}\n", "import outside;\n", " + outside.weight()");
    let observed: Value = serde_json::from_slice(&tree.query("package-graph . --portable --json", 1)).unwrap();
    assert_eq!(observed["format"], "wang-package-graph/portable-1");
    assert_eq!(observed["ok"], false);
    assert!(observed["graph"].is_null());
    let issues = observed["diagnostics"].as_array().unwrap();
    assert!(!issues.is_empty());
    assert!(issues.iter().all(|d| d["message"] == "could not load a local source or dependency"));
    let serialized = serde_json::to_string(&observed).unwrap();
    assert!(!serialized.contains("../outside") && !serialized.contains("wang-portable-graph-"));
}
