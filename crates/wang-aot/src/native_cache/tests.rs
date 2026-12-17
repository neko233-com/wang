use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use hmac::{Hmac, Mac};
use wang_core::driver::build_native_source;

use super::*;

type TestMac = Hmac<Sha256>;

// Fresh credentials and paths supplied only to unit tests. The CLI has no
// test override, and tests do not initialize DPAPI or touch LocalAppData.
struct TestIdentity(u8);

impl Protector for TestIdentity {
    fn protect(&self, plaintext: &[u8]) -> Option<Vec<u8>> {
        let mut mac = TestMac::new_from_slice(&[self.0; 32]).unwrap();
        mac.update(plaintext);
        let mut blob = mac.finalize().into_bytes().to_vec();
        blob.extend_from_slice(plaintext);
        Some(blob)
    }

    fn unprotect(&self, ciphertext: &[u8]) -> Option<Vec<u8>> {
        let (tag, payload) = ciphertext.split_at_checked(32)?;
        let mut mac = TestMac::new_from_slice(&[self.0; 32]).unwrap();
        mac.update(payload);
        mac.verify_slice(tag).ok()?;
        Some(payload.to_vec())
    }
}

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let base = std::env::temp_dir();
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = base.join(format!("wang-object-cache-test-{}-{id}", std::process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create cache fixture: {error}"),
            }
        }
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn store(&self, identity: u8, variant: u8) -> FilesystemStore<TestIdentity> {
        FilesystemStore { directory: self.0.clone(), image: [variant; 32], protector: TestIdentity(identity) }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for name in ["wang.toml", "wang.lock", "main.wang", "value.wang", "object-v1", "object-v1.stage-0", "relink.obj", "relink.exe"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        for name in ["vendor/wang.toml", "vendor/lib.wang"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(self.0.join("vendor"));
        let _ = fs::remove_dir(&self.0);
    }
}

fn plan<'a>(origin: &'a CheckedNativeSource, fast: bool) -> AotCompiler<'a> {
    AotCompiler::new(
        origin.build(), false, Some("x86_64-pc-windows-msvc"), Vec::new(), fast,
    ).unwrap()
}

#[test]
fn cache_admission_uses_the_selected_lane_and_same_checked_build() {
    let fixture = Fixture::new();
    fixture.write("wang.toml", "[package]\nname=\"lane\"\nentry=\"main.wang\"\n");
    fixture.write("main.wang", "fn main() {}");
    let source = build_native_source(&fixture.0, None).unwrap();
    let fresh = build_native_source(&fixture.0, None).unwrap();
    let mut compiler = plan(&source, false);
    let build = source.build();
    assert_eq!(admitted(&source, build, &compiler, false), compiler.self_link_win64);
    assert!(!admitted(&fresh, build, &compiler, false));
    assert!(!admitted(&source, build, &compiler, true));
    assert!(!admitted(&source, build, &plan(&source, true), false));
    compiler.self_link_win64 = false;
    assert!(!admitted(&source, build, &compiler, false));
}

#[test]
fn checked_package_cache_keys_are_exact_and_separate_from_stems() {
    let fixture = Fixture::new();
    fixture.write("wang.toml", r#"[package]
name = "source"
entry = "main.wang"
[dependencies]
Tone = { path = "vendor" }
tone = { path = "vendor" }
"#);
    fs::create_dir(fixture.0.join("vendor")).unwrap();
    fixture.write("vendor/wang.toml", "[package]\nname=\"palette\"\nentry=\"lib.wang\"\n");
    fixture.write("vendor/lib.wang", "pub fn ready() -> bool { return true; }");
    fixture.write("main.wang", "import Tone as a; import tone as b; fn main() {}");
    let mut origin = build_native_source(&fixture.0, None).unwrap();
    let store = fixture.store(1, 10);
    let selected = |name: &str| {
        let compiler = AotCompiler::with_packages(
            origin.build(), false, Some("x86_64-pc-windows-msvc"), Vec::new(), false,
            &std::collections::BTreeSet::from([name.to_owned()]),
        ).unwrap();
        assert_eq!(compiler.pruned_modules.len(), 1);
        key(&store, &origin, &compiler)
    };
    let lower = selected("tone");
    assert_ne!(selected("Tone"), lower);
    assert_eq!(selected("tone"), lower);
    assert_ne!(key(&store, &origin, &plan(&origin, false)), lower);
    // The old namespace remains literal: it can contain the same text as
    // the qualified CLI request but must never select a package or hit it.
    origin.prune_modules(&std::collections::HashSet::from(["pkg:tone".to_owned()]));
    let bare = plan(&origin, false);
    assert!(bare.pruned_modules.is_empty());
    assert_ne!(key(&store, &origin, &bare), lower);
}

#[test]
fn native_package_cut_refuses_a_kept_nominal_constructor() {
    let fixture = Fixture::new();
    fixture.write("wang.toml", r#"[package]
name = "gateway"
entry = "main.wang"
[dependencies]
Wire = { path = "vendor" }
"#);
    fs::create_dir(fixture.0.join("vendor")).unwrap();
    fixture.write("vendor/wang.toml", "[package]\nname=\"wire\"\nentry=\"lib.wang\"\n");
    for source in ["vendor/lib.wang", "value.wang"] {
        fixture.write(source, "pub class Packet { port: int32; }");
    }

    for (body, denied) in [
        ("fn main() { let packet = new local.Packet { port: 4000 }; Io.Println(packet.port); }", false),
        (r#"fn next_port() -> int32 { Io.Println("field operand"); return 4000; }
fn main() { let packet = new other.Packet { port: next_port() }; Io.Println(packet.port); }"#, true),
        (r#"let boot = new other.Packet { port: ParseI32("bad port") };
fn main() { Io.Println(boot.port); }"#, true),
    ] {
        let text = format!(r#"import Wire as other;
import "value.wang" as local;
{body}"#);
        fixture.write("main.wang", &text);
        let origin = build_native_source(&fixture.0, None).unwrap();
        let selected = std::collections::BTreeSet::from(["Wire".to_owned()]);
        let compiler = AotCompiler::with_packages(
            origin.build(), false, Some("x86_64-pc-windows-msvc"), Vec::new(), false, &selected,
        ).unwrap();
        assert_eq!(compiler.pruned_modules.len(), 1);
        let (&module, reason) = compiler.pruned_modules.iter().next().unwrap();
        assert_eq!(reason, "pkg:Wire");
        let result = compiler.compile();
        if denied {
            let error = result.unwrap_err();
            assert!(error.contains(&format!(
                "module `pkg:Wire` is pruned from the product; constructor `m{module}::Packet`"
            )), "{error}");
        } else {
            let (object, _, _) = result.unwrap();
            assert!(!object.is_empty(), "same short name from retained module compiles");
        }
    }
}

#[test]
fn persisted_coff_hit_reuses_exact_object_and_never_calls_codegen() {
    let fixture = Fixture::new();
    fixture.write("main.wang", r#"
        @route("stable")
        fn action() {}
        fn main() {
            Io.Println(Reflect.Get("fn:action", "route", "value"));
            let selector = "fn:action";
            Io.Println(Reflect.Get(selector, "route", "value"));
        }
    "#);
    let origin = build_native_source(&fixture.0, None).unwrap();
    let store = fixture.store(1, 10);
    let compiler = plan(&origin, false);
    let input = key(&store, &origin, &compiler);
    let calls = Cell::new(0);
    let ((cold, thunks, metadata), hit) = get_or_codegen(Some((&store, &input)), || {
        calls.set(calls.get() + 1);
        compiler.compile()
    }).unwrap();
    assert!(!hit);
    assert_eq!(calls.get(), 1);
    assert!(thunks.is_empty());
    assert!(metadata.folded_calls > 0);
    assert!(metadata.dynamic_calls > 0 && metadata.table_bytes > 0);
    assert_eq!(plan(&origin, false).compile().unwrap().0, cold);
    store.save(&input, &cold, &metadata);

    let fresh_origin = build_native_source(&fixture.0, None).unwrap();
    let reader = fixture.store(1, 10);
    let next_input = key(&reader, &fresh_origin, &plan(&fresh_origin, false));
    assert_eq!(next_input, input);
    let ((warm, _, warm_evidence), hit) = get_or_codegen(Some((&reader, &next_input)), || {
        panic!("warm Wang object ran codegen");
    }).unwrap();
    assert!(hit);
    assert_eq!(warm, cold);
    assert_eq!(serde_json::to_value(&warm_evidence).unwrap(), serde_json::to_value(&metadata).unwrap());

    fixture.write("object-v1.stage-0", "partial, never published");
    assert_eq!(reader.load(&input).unwrap().0, cold);
    assert!(fixture.store(2, 10).load(&input).is_none(), "foreign user receipt");
    assert!(reader.load(&[123; 32]).is_none(), "wrong key");
    let path = fixture.0.join("object-v1");
    let mut broken = fs::read(&path).unwrap();
    broken[0] ^= 1;
    fs::write(&path, broken).unwrap();
    let ((replacement, _, evidence), hit) = get_or_codegen(Some((&reader, &input)), || {
        calls.set(calls.get() + 1);
        plan(&fresh_origin, false).compile()
    }).unwrap();
    assert!(!hit);
    assert_eq!(calls.get(), 2);
    assert_eq!(replacement, cold);
    reader.save(&input, &replacement, &evidence);
    assert_eq!(reader.load(&input).unwrap().0, cold);
    reader.save(&input, b"authenticated but not a relocatable object", &evidence);
    assert!(reader.load(&input).is_none());
}

#[test]
fn current_source_interface_profile_lock_pruning_and_toolchain_invalidate() {
    let fixture = Fixture::new();
    fixture.write("main.wang", r#"import "value.wang" as dep; fn main() { Io.Println(dep.get() + 1); }"#);
    fixture.write("value.wang", "pub fn get() -> int { return 1; }");
    fixture.write("wang.toml", r#"
[package]
name = "object-key"
entry = "main.wang"
[modules.profiles.alpha]
allow = ["Io"]
[modules.profiles.beta]
allow = ["Io"]
[modules.profiles.closed]
deny = ["Io"]
"#);
    fixture.write("wang.lock", "version = 1\n");
    let store = fixture.store(1, 10);
    let baseline = build_native_source(&fixture.0, Some("alpha")).unwrap();
    let initial = key(&store, &baseline, &plan(&baseline, false));
    let (object, _, evidence) = plan(&baseline, false).compile().unwrap();
    store.save(&initial, &object, &evidence);

    let lookup = |origin: &CheckedNativeSource, reader: &dyn Store, fast| {
        let changed = key(reader, origin, &plan(origin, fast));
        assert_ne!(changed, initial);
        assert!(reader.load(&changed).is_none());
    };
    lookup(&baseline, &store, true);
    lookup(&baseline, &fixture.store(1, 11), false);
    let other_isa = AotCompiler::new(
        baseline.build(), false, Some("x86_64-unknown-linux-musl"), Vec::new(), false,
    ).unwrap();
    assert_ne!(key(&store, &baseline, &other_isa), initial);
    lookup(&build_native_source(&fixture.0, Some("beta")).unwrap(), &store, false);
    let mut pruned = build_native_source(&fixture.0, Some("alpha")).unwrap();
    pruned.prune_modules(&std::collections::HashSet::from(["unused".to_string()]));
    lookup(&pruned, &store, false);
    let denied = build_native_source(&fixture.0, Some("closed"));
    assert!(denied.is_err(), "fresh policy denied Io despite a stored object");
    assert!(store.load(&initial).is_some());

    fixture.write("wang.lock", "version = 1\n# exact lock bytes changed\n");
    lookup(&build_native_source(&fixture.0, Some("alpha")).unwrap(), &store, false);
    fixture.write("wang.lock", "version = 1\n");
    let dep = fixture.0.join("value.wang");
    let stamp = fs::metadata(&dep).unwrap().modified().unwrap();
    fixture.write("value.wang", "pub fn get() -> int { return 9; }");
    OpenOptions::new().write(true).open(dep).unwrap()
        .set_times(fs::FileTimes::new().set_modified(stamp)).unwrap();
    let changed = build_native_source(&fixture.0, Some("alpha")).unwrap();
    fixture.write("value.wang", "pub fn get() -> int32 { return 9; }");
    let new_interface = build_native_source(&fixture.0, Some("alpha")).unwrap();
    lookup(&new_interface, &store, false);
    assert_ne!(new_interface.fingerprint(), changed.fingerprint());
    lookup(&changed, &store, false);
    assert_ne!(plan(&changed, false).compile().unwrap().0, object);
    fixture.write("value.wang", "pub fn get(n: int) -> int { return n; }");
    assert!(build_native_source(&fixture.0, Some("alpha")).is_err(), "no hit can hide a changed imported signature");
}



#[cfg(all(windows, target_env = "msvc"))]
#[test]
fn the_build_entry_point_relinks_after_the_original_outputs_are_removed() {
    use std::process::Command;

    let fixture = Fixture::new();
    fixture.write("wang.toml", "[package]\nname = \"relink\"\nentry = \"main.wang\"\n");
    fixture.write("main.wang", "fn main() { Io.Println(42); }");
    let source = build_native_source(&fixture.0, None).unwrap();
    let old = fixture.store(3, 10);
    let compile = |source: &CheckedNativeSource, store: &dyn Store| {
        super::super::build_bin_impl(
            source.build(), Some(&fixture.0), false, None, false, Some((source, store)),
            crate::WindowsSubsystem::Console, &std::collections::BTreeSet::new(), None,
        ).unwrap()
    };
    let first = compile(&source, &old);
    let object = fs::read(&first.object).unwrap();
    let executable = fs::read(&first.executable).unwrap();
    assert!(fixture.0.join("object-v1").exists());
    fs::remove_file(first.object).unwrap();
    fs::remove_file(first.executable).unwrap();

    let next = build_native_source(&fixture.0, None).unwrap();
    let reader = fixture.store(3, 10);
    let second = compile(&next, &reader);
    assert_eq!(fs::read(second.object).unwrap(), object);
    assert_eq!(fs::read(&second.executable).unwrap(), executable);
    let run = Command::new(second.executable).output().unwrap();
    assert!(run.status.success());
    assert_eq!(run.stdout, b"42\n");
}

#[test]
fn policy_list_order_and_duplicates_reuse_exact_native_object() {
    let fixture = Fixture::new();
    fs::create_dir(fixture.0.join("vendor")).unwrap();
    fixture.write("main.wang", r#"
import dep;
fn main() { Io.Println(dep.value()); }
"#);
    fixture.write("vendor/lib.wang", "pub fn value() -> int { return 42; }");
    fixture.write("wang.lock", "version = 1\n");
    let root = r#"
[package]
name = "canonical-policy-key"
entry = "main.wang"
[dependencies]
dep = { path = "vendor" }
[modules]
allow = ["dep", "Io", "Math"]
deny = ["Crypto", "Time"]
[modules.profiles.dev]
allow = ["dep", "Io", "Math"]
deny = ["Json", "Bytes"]
"#;
    let equivalent_root = r#"
[package]
name = "canonical-policy-key"
entry = "main.wang"
[dependencies]
dep = { path = "vendor" }
[modules]
allow = ["Math", "dep", "Io", "dep"]
deny = ["Time", "Crypto", "Time"]
[modules.profiles.dev]
allow = ["Io", "Math", "dep", "Io"]
deny = ["Bytes", "Json", "Bytes"]
"#;
    let dependency = r#"
[package]
name = "vendor-proof"
entry = "lib.wang"
[modules]
allow = ["Bytes", "Io"]
deny = ["Crypto", "Time"]
[modules.profiles.dev]
allow = ["Bytes", "Io"]
deny = ["Task", "Json"]
"#;
    let equivalent_dependency = dependency
        .replace(r#"["Bytes", "Io"]"#, r#"["Io", "Bytes", "Io"]"#)
        .replace(r#"["Crypto", "Time"]"#, r#"["Time", "Crypto", "Time"]"#)
        .replace(r#"["Task", "Json"]"#, r#"["Json", "Task", "Json"]"#);
    fixture.write("wang.toml", root);
    fixture.write("vendor/wang.toml", dependency);

    let store = fixture.store(1, 10);
    let baseline = build_native_source(&fixture.0, Some("dev")).unwrap();
    let first = plan(&baseline, false);
    let old_key = key(&store, &baseline, &first);
    let ((object, _, evidence), hit) = get_or_codegen(Some((&store, &old_key)), || first.compile()).unwrap();
    assert!(!hit, "fresh store must take cold codegen");
    store.save(&old_key, &object, &evidence);

    fixture.write("wang.toml", equivalent_root);
    fixture.write("vendor/wang.toml", &equivalent_dependency);
    let equivalent = build_native_source(&fixture.0, Some("dev")).unwrap();
    assert_eq!(equivalent.build().allowed_modules, baseline.build().allowed_modules);
    assert_eq!(equivalent.build().pruned_modules, baseline.build().pruned_modules);
    assert_eq!(equivalent.fingerprint(), baseline.fingerprint());
    assert_eq!(plan(&equivalent, false).compile().unwrap().0, object, "fresh COFF matches cold");
    let reader = fixture.store(1, 10);
    let new_key = key(&reader, &equivalent, &plan(&equivalent, false));
    let ((reused, _, _), hit) = get_or_codegen(Some((&reader, &new_key)), || {
        panic!("equivalent effective policy regenerated code");
    }).unwrap();
    assert!(hit);
    assert_eq!(reused, object);

    // Even an unused grant is a set change, including in a resolved dependency.
    fixture.write("vendor/wang.toml", &equivalent_dependency.replace(
        r#"["Io", "Bytes", "Io"]"#, r#"["Io", "Bytes", "Assert", "Io"]"#,
    ));
    let changed = build_native_source(&fixture.0, Some("dev")).unwrap();
    let changed_key = key(&reader, &changed, &plan(&changed, false));
    assert_ne!(changed_key, new_key);
    assert!(reader.load(&changed_key).is_none());

    // A deny is authorization, not cache policy. The currently denied
    // source must fail checking before it can offer any key.
    fixture.write("wang.toml", &equivalent_root.replace(
        r#"["Bytes", "Json", "Bytes"]"#, r#"["Bytes", "Io", "Json", "Bytes"]"#,
    ));
    let denied = build_native_source(&fixture.0, Some("dev")).err().expect("deny Io");
    assert!(denied.iter().any(|diag| diag.code.as_deref() == Some("E_MODULE_DENIED")));
    assert!(reader.load(&new_key).is_some());
}
