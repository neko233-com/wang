use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use wang_core::driver::{build_project, build_project_cached, Build, SourceWatchSession, WatchCheckStats};
use wang_core::loader::{ParseCache, ParseStats};
use wang_core::manifest::{Dependency, Manifest, ModuleProfile, Project};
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
        for file in ["main.wang", "value.wang", "clean.wang", "other.wang", "wang.lock", "wang.toml"] {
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

// The checked result records the resolved graph, not just the importing
// module or dependency's text. A new origin with the same bytes must check.
#[test]
fn source_watch_hits_only_with_exact_current_graph_policy_and_locks() {
    let root = Probe::new();
    let left = Probe::new();
    let right = Probe::new();
    left.write("wang.toml", "[package]\nname = 'dep'\nentry = 'value.wang'\n");
    right.write("wang.toml", "[package]\nname = 'dep'\nentry = 'value.wang'\n");
    for dep in [&left, &right] {
        dep.write("value.wang", "pub fn get() -> int { return 7; }");
        dep.write("wang.lock", "version = 1\n");
    }
    root.write("main.wang", "import dep; fn main() { Io.Println(dep.get() + 1); }");
    let mut project = root.project();
    project.manifest.modules.profiles.insert("dev".into(), ModuleProfile {
        allow: vec!["Io".into(), "dep".into()],
        deny: Vec::new(),
    });
    project.manifest.modules.profiles.insert("unused".into(), ModuleProfile::default());
    project.manifest.dependencies.insert("dep".into(), Dependency {
        path: Some(left.0.to_str().unwrap().into()),
        ..Dependency::default()
    });
    let mut session = SourceWatchSession::default();
    let first = session.build_project(&project, Some("dev")).unwrap();
    project.manifest.modules.profiles.get_mut("unused").unwrap().allow.push("Assert".into());
    let warm = session.build_project(&project, Some("dev")).unwrap();
    assert!(Arc::ptr_eq(&first.program, &warm.program));
    assert_eq!(session.check_stats(), WatchCheckStats { hits: 1, checks: 1 });
    assert_eq!(output(warm), output(build_project(&project, Some("dev")).unwrap()));

    left.write("wang.lock", "version = 1\n# same parsed lock, different bytes\n");
    let changed_lock = session.build_project(&project, Some("dev")).unwrap();
    assert!(!Arc::ptr_eq(&first.program, &changed_lock.program));
    let invalid = project.clone();
    left.write("wang.lock", "version = 2\n");
    let diagnostics = session.build_project(&invalid, Some("dev")).err().unwrap();
    assert!(diagnostics.iter().any(|diag| diag.message.contains("unsupported dependency lock version")));
    assert_eq!(session.check_stats(), WatchCheckStats { hits: 1, checks: 2 });

    // Clear any possibility of a stale module alias, even though the source
    // and effective policy are bit-identical for this other dependency.
    project.manifest.dependencies.get_mut("dep").unwrap().path = Some(right.0.to_str().unwrap().into());
    let new_origin = session.build_project(&project, Some("dev")).unwrap();
    assert!(!Arc::ptr_eq(&changed_lock.program, &new_origin.program));
    assert_ne!(changed_lock.program.modules[1].package_root, new_origin.program.modules[1].package_root);

    // A syntactically valid interface edit cannot hit or replace old code.
    right.write("value.wang", "pub fn get() -> string { return \"not an int\"; }");
    assert!(session.build_project(&project, Some("dev")).is_err());
    assert_eq!(session.check_stats(), WatchCheckStats { hits: 1, checks: 4 });
    assert_eq!(output(new_origin), "8\n");
}

#[test]
fn source_watch_does_not_retain_dead_checked_generations() {
    let fixture = Probe::new();
    fixture.write("main.wang", "fn main() {}");
    let project = fixture.project();
    let mut session = SourceWatchSession::default();
    let program = session.build_project(&project, None).unwrap().program;
    let old = Arc::downgrade(&program);
    drop(program);
    assert!(old.upgrade().is_none());
    assert!(session.build_project(&project, None).is_ok());
    assert_eq!(session.parse_stats(), ParseStats { hits: 1, misses: 1 });
    assert_eq!(session.check_stats(), WatchCheckStats { hits: 0, checks: 2 });
}

// The changed producer has no replay eligibility even when only its return
// value changes. The clean private body must replay exactly its own slots.
#[test]
fn scalar_watch_replay_matches_cold_and_still_checks_transitive_effects() {
    let fixture = Probe::new();
    fixture.write("main.wang", r#"
import "clean.wang" as clean;
import "value.wang" as dirty;
@NoAlloc fn contract() -> int { return dirty.get(); }
fn main() { Io.Println(clean.value(3) + contract()); }
"#);
    fixture.write("clean.wang", r#"
var global_value: int = 5;
fn quiet(seed: int) -> int {
    var value = seed;
    value = (value + 1) * 2 - 1;
    return value;
}
fn with_cast(seed: int) -> int { return seed as int64; }
fn reads_global(seed: int) -> int { return seed + global_value; }
fn with_call(seed: int) -> int { return quiet(seed); }
pub fn value(seed: int) -> int { return quiet(seed); }
"#);
    fixture.write("value.wang", "pub fn get() -> int { return 10; }");
    let project = fixture.project();
    let mut session = SourceWatchSession::with_body_replay(true);
    let first = session.build_project(&project, None).unwrap();
    assert_eq!(session.body_stats().unwrap().replayed, 0);

    fixture.write("value.wang", "pub fn get() -> int { return 12; }");
    let warm = session.build_project(&project, None).unwrap();
    let cold = build_project(&project, None).unwrap();
    assert!(!Arc::ptr_eq(&first.program, &warm.program));
    assert_eq!(session.body_stats().unwrap().replayed, 1);
    assert_eq!(session.body_stats().unwrap().checked, 15);
    assert_eq!(warm.program.types, cold.program.types);
    assert_eq!(warm.program.resolutions, cold.program.resolutions);
    assert_eq!(output(cold), "19\n");

    fixture.write("value.wang", r#"pub fn get() -> int { let a = "a" + "b"; return 12; }"#);
    let fail = |errors: Vec<wang_core::Diagnostic>| {
        errors.into_iter().filter_map(|diag| diag.code).collect::<Vec<_>>()
    };
    let diagnostics = fail(session.build_project(&project, None).err().unwrap());
    assert_eq!(diagnostics, ["E_EFFECT_UNPROVEN"]);
    assert_eq!(diagnostics, fail(build_project(&project, None).err().unwrap()));
    assert_eq!(session.body_stats().unwrap().replayed, 2);
    // Keep the prior successful Build alive across the failed generation.
    assert_eq!(output(warm), "19\n");
}

#[test]
fn scalar_watch_falls_back_on_range_shift_config_change_or_lost_proof() {
    let fixture = Probe::new();
    fixture.write("main.wang", r#"
import "value.wang" as dirty;
import "clean.wang" as clean;
fn main() { Io.Println(clean.value(dirty.get())); }
"#);
    fixture.write("clean.wang",
        "fn quiet(x: int) -> int { return x + 1; } pub fn value(x: int) -> int { return quiet(x); }");
    fixture.write("value.wang", "pub fn get() -> int { return 3; }");
    fixture.write("wang.lock", "version = 1\n");
    let mut project = fixture.project();
    let mut session = SourceWatchSession::with_body_replay(true);
    let first = session.build_project(&project, None).unwrap();
    fixture.write("value.wang", "pub fn get() -> int { return 4; }");
    let warm = session.build_project(&project, None).unwrap();
    assert_eq!(session.body_stats().unwrap().replayed, 1);

    // A different number of expressions in the earlier dirty module shifts
    // the clean suffix's dense slots. We do not rebase or copy those slots.
    fixture.write("value.wang", "pub fn get() -> int { return 4 + 1; }");
    let shifted = session.build_project(&project, None).unwrap();
    assert_eq!(session.body_stats().unwrap().replayed, 1);
    let cold = build_project(&project, None).unwrap();
    assert_eq!(shifted.program.types, cold.program.types);
    assert_eq!(shifted.program.resolutions, cold.program.resolutions);

    fixture.write("value.wang", "pub fn get() -> int { return 6 + 1; }");
    fixture.write("wang.lock", "version = 1\n# changed exact lock bytes\n");
    let lock = session.build_project(&project, None).unwrap();
    assert_eq!(session.body_stats().unwrap().replayed, 1);

    project.manifest.modules.allow = vec!["Io".into()];
    fixture.write("value.wang", "pub fn get() -> int { return 8 + 1; }");
    let policy = session.build_project(&project, None).unwrap();
    assert_eq!(session.body_stats().unwrap().replayed, 1);

    // Keep the source body shape but change the declaration/header.
    fixture.write("value.wang", "pub fn get() -> int64 { return 9 + 1; }");
    let signature = session.build_project(&project, None).unwrap();
    assert_eq!(session.body_stats().unwrap().replayed, 1);
    let proof = Arc::downgrade(&signature.program);
    drop(signature);
    assert!(proof.upgrade().is_none(), "receipt must not own the checked program");
    fixture.write("value.wang", "pub fn get() -> int64 { return 10 + 1; }");
    assert!(session.build_project(&project, None).is_ok());
    assert_eq!(session.body_stats().unwrap().replayed, 1);
    drop((first, warm, shifted, lock, policy));
}

#[test]
fn scalar_watch_falls_back_on_import_origin_global_or_ownership_changes() {
    let fixture = Probe::new();
    let main = r#"
import "value.wang" as dirty;
import "clean.wang" as clean;
fn main() { Io.Println(clean.value(dirty.get())); }
"#;
    let body = "pub fn get() -> int { return 3; }";
    fixture.write("main.wang", main);
    fixture.write("clean.wang",
        "fn quiet(x: int) -> int { return x + 1; } pub fn value(x: int) -> int { return quiet(x); }");
    fixture.write("value.wang", body);
    fixture.write("other.wang", body);
    let project = fixture.project();
    let mut session = SourceWatchSession::with_body_replay(true);
    let first = session.build_project(&project, None).unwrap();

    // Same module order/numeric id and equal bytes, but a different origin.
    fixture.write("main.wang", &main.replace("value.wang", "other.wang"));
    let alias = session.build_project(&project, None).unwrap();
    assert_eq!(session.body_stats().unwrap().replayed, 0);
    assert_ne!(first.program.modules[1].source.path, alias.program.modules[1].source.path);

    fixture.write("other.wang", "var g: int = 4; pub fn get() -> int { return g; }");
    let global = session.build_project(&project, None).unwrap();
    assert_eq!(session.body_stats().unwrap().replayed, 0);
    assert_eq!(output(build_project(&project, None).unwrap()), "5\n");

    // An ownership-bearing signature isn't an edit of just an existing body.
    fixture.write("other.wang", "pub fn get(take value: int) -> int { return value; }");
    let diagnostics = |errors: Vec<wang_core::Diagnostic>| {
        let mut comparable: Vec<_> = errors.into_iter().map(|d| (d.code, d.message)).collect();
        comparable.sort();
        comparable
    };
    let warm = diagnostics(session.build_project(&project, None).err().unwrap());
    let cold = diagnostics(build_project(&project, None).err().unwrap());
    assert!(!warm.is_empty());
    assert_eq!(warm, cold);
    assert_eq!(session.body_stats().unwrap().replayed, 0);
    assert_eq!(output(global), "5\n");
}

#[test]
fn source_watch_consumed_rejected_source_beats_the_pre_poll_and_repair() {
    for rejected in [
        &b"pub fn get() -> int { return missing_value; }"[..], // checker
        b"pub fn get() -> int {", // parse
        b"\xff", // local sibling decode
    ] {
        let root = Probe::new();
        root.write("main.wang", r#"import "value.wang" as dep; fn main() { Io.Println(dep.get()); }"#);
        root.write("value.wang", "pub fn get() -> int { return 1; }");
        let project = root.project();
        let mut session = SourceWatchSession::default();
        let initial = session.build_project(&project, None).unwrap();
        let old = session.snapshot_for_build(&initial, None);

        // The poll sees a valid edit. During compilation a partially saved
        // version is consumed, then the editor restores the exact poll value.
        let good = "pub fn get() -> int { return 2; }";
        root.write("value.wang", good);
        let poll = old.recapture();
        assert_ne!(poll, old);
        fs::write(root.0.join("value.wang"), rejected).unwrap();
        let errors = session.build_project(&project, None).err().unwrap();
        assert!(!errors.is_empty());
        let bad_sample = poll.recapture();
        root.write("value.wang", good);
        let failed = poll.after_failed_attempt(&initial.watch_paths, session.take_failed_watch());
        assert_eq!(failed, bad_sample, "unchanged rejected bytes must not spin");
        let repaired = failed.recapture();
        assert_eq!(repaired, poll);
        assert_ne!(repaired, failed, "lost a repair before failure capture");
        let warm = session.build_project(&project, None).unwrap();
        let settled = session.snapshot_for_build(&warm, Some(&repaired));
        assert_eq!(settled.recapture(), settled);
        assert_eq!(output(initial), "1\n");
        let cold = output(build_project(&project, None).unwrap());
        assert_eq!(cold, "2\n");
        assert_eq!(output(warm), cold);
    }
}

fn watch_path_dependency(root: &Probe, dep: &Probe) -> Project {
    let mut project = root.project();
    project.manifest.dependencies.insert("dep".into(), Dependency {
        path: Some(dep.0.to_str().unwrap().into()), ..Dependency::default()
    });
    project
}

#[test]
fn source_watch_consumed_path_manifest_survives_new_import_and_checker_failure() {
    for reject in [false, true] {
        let root = Probe::new();
        let dep = Probe::new();
        root.write("main.wang", "fn main() { Io.Println(1); }");
        let first_manifest = "[package]\nname='dep'\nentry='value.wang'\n";
        dep.write("wang.toml", first_manifest);
        dep.write("value.wang", if reject {
            "pub fn different() -> int { return 7; }"
        } else {
            "pub fn get() -> int { return 7; }"
        });
        dep.write("other.wang", "pub fn get() -> int { return 9; }");
        let project = watch_path_dependency(&root, &dep);
        let mut session = SourceWatchSession::default();
        let initial = session.build_project(&project, None).unwrap();
        let old = session.snapshot_for_build(&initial, None);
        let manifest = fs::canonicalize(&dep.0).unwrap().join("wang.toml");
        assert!(!initial.watch_paths.contains(&manifest));

        root.write("main.wang", "import dep; fn main() { Io.Println(dep.get()); }");
        let poll = old.recapture();
        let candidate = session.build_project(&project, None);
        assert_eq!(candidate.is_err(), reject);
        let stamp = fs::metadata(&manifest).unwrap().modified().unwrap();
        dep.write("wang.toml", &first_manifest.replace("value", "other"));
        fs::OpenOptions::new().write(true).open(&manifest).unwrap().set_modified(stamp).unwrap();
        let observed = match candidate {
            Ok(build) => {
                let snapshot = session.snapshot_for_build(&build, Some(&poll));
                assert_eq!(output(build), "7\n");
                snapshot
            }
            Err(_) => {
                assert_eq!(session.check_stats().checks, 2, "must reach checker");
                poll.after_failed_attempt(&initial.watch_paths, session.take_failed_watch())
            }
        };
        let changed = observed.recapture();
        assert_ne!(observed, changed, "unseen manifest acknowledged: reject={reject}");
        let recovered = session.build_project(&project, None).unwrap();
        let settled = session.snapshot_for_build(&recovered, Some(&changed));
        assert_eq!(settled.recapture(), settled);
        assert_eq!(output(initial), "1\n");
        let cold = output(build_project(&project, None).unwrap());
        assert_eq!(cold, "9\n");
        assert_eq!(output(recovered), cold);
    }
}

#[test]
fn source_watch_consumed_manifest_refreshes_on_an_exact_checked_hit() {
    let root = Probe::new();
    let dep = Probe::new();
    root.write("main.wang", "import dep; fn main() { Io.Println(dep.get()); }");
    dep.write("value.wang", "pub fn get() -> int { return 5; }");
    let original = "[package]\nname='dep'\nentry='value.wang' # A\n";
    dep.write("wang.toml", original);
    let project = watch_path_dependency(&root, &dep);
    let mut session = SourceWatchSession::default();
    let first = session.build_project(&project, None).unwrap();
    let baseline = session.snapshot_for_build(&first, None);
    dep.write("wang.toml", &original.replace("# A", "# B"));
    let poll = baseline.recapture();
    assert_ne!(baseline, poll);
    dep.write("wang.toml", &original.replace("# A", "# C"));
    let second = session.build_project(&project, None).unwrap();
    assert!(Arc::ptr_eq(&first.program, &second.program));
    let consumed = poll.recapture();
    dep.write("wang.toml", &original.replace("# A", "# B"));
    let latest = session.snapshot_for_build(&second, Some(&poll));
    assert_eq!(latest, consumed, "must use C, not the old A or the poll B");
    let changed = latest.recapture();
    assert_ne!(changed, latest);
    let retry = session.build_project(&project, None).unwrap();
    let settled = session.snapshot_for_build(&retry, Some(&changed));
    assert_eq!(settled.recapture(), settled);
    assert_eq!(session.check_stats(), WatchCheckStats { checks: 1, hits: 2 });
    assert_eq!(output(retry), "5\n");
}

#[test]
fn source_watch_consumed_loader_failure_does_not_admit_new_external_paths() {
    let root = Probe::new();
    let dep = Probe::new();
    root.write("main.wang", "fn main() { Io.Println(1); }");
    dep.write("wang.toml", "[package]\nname='dep'\nentry='value.wang'\n");
    dep.write("value.wang", "pub fn get() -> int {");
    let project = watch_path_dependency(&root, &dep);
    let mut session = SourceWatchSession::default();
    let initial = session.build_project(&project, None).unwrap();
    let old = session.snapshot_for_build(&initial, None);
    root.write("main.wang", "import dep; fn main() { Io.Println(dep.get()); }");
    let poll = old.recapture();
    assert!(session.build_project(&project, None).is_err());
    let failed = poll.after_failed_attempt(&initial.watch_paths, session.take_failed_watch());
    dep.write("wang.toml", "[package]\nname='dep'\nentry='other.wang'\n");
    dep.write("value.wang", "pub fn get() -> int { return 3; }");
    assert_eq!(failed.recapture(), failed);
    assert_eq!(session.check_stats().checks, 1);
    assert_eq!(output(initial), "1\n");
}

#[test]
fn source_watch_lock_baseline_initial_creation_replacement_and_repair() {
    for prior in [None, Some("version = 1\n")] {
        let root = Probe::new();
        root.write("main.wang", "fn main() { Io.Println(17); }");
        if let Some(value) = prior { root.write("wang.lock", value); }
        let mut session = SourceWatchSession::default();
        let project = root.project();
        let initial = session.build_project(&project, None).unwrap();

        // An editor saved after validation, before the CLI recorded the first sample.
        root.write("wang.lock", "version = 9\n");
        let baseline = session.snapshot_for_build(&initial, None);
        let changed = baseline.recapture();
        assert_ne!(changed, baseline, "an unvalidated first lock was acknowledged");
        let diagnostics = session.build_project(&project, None).err().unwrap();
        assert_eq!(diagnostics[0].code.as_deref(), Some("E_PACKAGE_LOCK"));
        let failed = changed.after_failed_attempt(&initial.watch_paths, session.take_failed_watch());
        assert_eq!(failed.recapture(), failed);
        assert_eq!(session.check_stats(), WatchCheckStats { hits: 0, checks: 1 });
        root.write("wang.lock", "version = 1\n");
        assert_ne!(failed.recapture(), failed);
        let recovered = session.build_project(&project, None).unwrap();
        assert_eq!(output(recovered), output(build_project(&project, None).unwrap()));
        assert_eq!(output(initial), "17\n");
    }
}

#[test]
fn source_watch_lock_baseline_new_dependency_and_checker_rejection() {
    for broken in [false, true] {
        let root = Probe::new();
        let dep = Probe::new();
        root.write("main.wang", "fn main() { Io.Println(1); }");
        dep.write("wang.toml", "[package]\nname = 'dep'\nentry = 'value.wang'\n");
        dep.write("value.wang", "pub fn get() -> int { return 7; }");
        dep.write("wang.lock", "version = 1 # A\n");
        let mut project = root.project();
        project.manifest.dependencies.insert("dep".into(), Dependency {
            path: Some(dep.0.to_str().unwrap().into()), ..Dependency::default()
        });
        let mut session = SourceWatchSession::default();
        let initial = session.build_project(&project, None).unwrap();
        let old = session.snapshot_for_build(&initial, None);
        let lock = fs::canonicalize(&dep.0).unwrap().join("wang.lock");
        assert!(!initial.watch_paths.contains(&lock)); // declared is not consumed
        let source = if broken {
            "import dep; fn main() { Io.Println(dep.missing()); }"
        } else {
            "import dep; fn main() { Io.Println(dep.get()); }"
        };
        root.write("main.wang", source);
        let before = old.recapture();
        let candidate = session.build_project(&project, None);
        assert_eq!(candidate.is_err(), broken);
        let stamp = fs::metadata(&lock).unwrap().modified().unwrap();
        dep.write("wang.lock", "version = 1 # B\n");
        fs::OpenOptions::new().write(true).open(&lock).unwrap().set_modified(stamp).unwrap();
        let baseline = match &candidate {
            Ok(build) => session.snapshot_for_build(build, Some(&before)),
            Err(_) => before.after_failed_attempt(&initial.watch_paths, session.take_failed_watch()),
        };
        let changed = baseline.recapture();
        assert_ne!(changed, baseline, "lost a same-size lock replacement, broken={broken}");
        let retry = session.build_project(&project, None);
        let cold = build_project(&project, None);
        match (retry, cold) {
            (Ok(warm), Ok(cold)) if !broken => {
                let settled = session.snapshot_for_build(&warm, Some(&changed));
                assert_eq!(settled.recapture(), settled);
                assert_eq!(output(warm), output(cold));
            }
            (Err(warm), Err(cold)) if broken => {
                assert_eq!(warm[0].message, cold[0].message);
                let settled = changed.after_failed_attempt(&initial.watch_paths, session.take_failed_watch());
                assert_eq!(settled.recapture(), settled);
            }
            _ => panic!("warm/cold result mismatch"),
        }
        assert_eq!(session.check_stats(), WatchCheckStats { hits: 0, checks: 3 });
        assert_eq!(output(initial), "1\n");
    }
}

#[test]
fn source_watch_lock_baseline_does_not_acknowledge_a_restored_pre_poll_value() {
    let root = Probe::new();
    root.write("main.wang", "fn main() {}");
    root.write("wang.lock", "version = 1 # A\n");
    let project = root.project();
    let mut session = SourceWatchSession::default();
    let initial = session.build_project(&project, None).unwrap();
    let old = session.snapshot_for_build(&initial, None);
    root.write("main.wang", "fn main() { Io.Println(2); }");
    let before = old.recapture();
    root.write("wang.lock", "version = 1 # B\n");
    let next = session.build_project(&project, None).unwrap();
    root.write("wang.lock", "version = 1 # A\n");
    let baseline = session.snapshot_for_build(&next, Some(&before));
    assert_ne!(baseline.recapture(), baseline, "validated B, not the earlier A");
    let retried = session.build_project(&project, None).unwrap();
    assert!(!Arc::ptr_eq(&retried.program, &next.program));
    assert_eq!(output(retried), "2\n");
}

#[cfg(windows)]
#[test]
fn source_watch_lock_baseline_uses_the_validated_windows_cache_root() {
    use wang_core::manifest::package_cache_dir;
    // This integration test binary otherwise uses only explicit path dependencies.
    // No pin and an existing cache marker: no network or Git invocation.
    struct RestoreHome(Option<std::ffi::OsString>);
    impl Drop for RestoreHome {
        fn drop(&mut self) {
            match &self.0 {
                Some(prior) => std::env::set_var("WANG_HOME", prior),
                None => std::env::remove_var("WANG_HOME"),
            }
        }
    }
    let root = Probe::new();
    let home = Probe::new();
    let _restore = RestoreHome(std::env::var_os("WANG_HOME"));
    std::env::set_var("WANG_HOME", &home.0);
    let git = "watch-lock-local-fixture";
    let package = package_cache_dir(git, None);
    assert!(package.starts_with(&home.0));
    fs::create_dir_all(package.join(".git")).unwrap();
    let cached = Probe(package);
    cached.write("wang.toml", "[package]\nname = 'dep'\nentry = 'value.wang'\n");
    cached.write("value.wang", "pub fn get() -> int { return 42; }");
    cached.write("wang.lock", "version = 1\n");
    root.write("main.wang", "import dep; fn main() { Io.Println(dep.get()); }");
    let mut project = root.project();
    project.manifest.dependencies.insert("dep".into(), Dependency {
        git: Some(git.into()), ..Dependency::default()
    });
    let mut session = SourceWatchSession::default();
    let initial = session.build_project(&project, None).unwrap();
    let lock = fs::canonicalize(&cached.0).unwrap().join("wang.lock");
    fs::remove_file(&lock).unwrap();
    let baseline = session.snapshot_for_build(&initial, None);
    let changed = baseline.recapture();
    fs::remove_dir(cached.0.join(".git")).unwrap();
    drop(cached);
    fs::remove_dir(home.0.join("pkg")).unwrap();
    assert!(initial.watch_paths.contains(&lock));
    assert_ne!(changed, baseline);
}
