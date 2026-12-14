use std::collections::BTreeMap;

use wang_core::driver::build_sources;
use wang_core::manifest::ModulePolicy;
use wang_core::wanglib::{LibPackage, ABI_VERSION};

fn package(required: Vec<String>, policy: ModulePolicy) -> LibPackage {
    let program = build_sources(
        "main.wang",
        &[("main.wang".to_string(), "fn main() { Io.Println(\"ok\"); }".to_string())],
    )
    .expect("fixture must compile");
    LibPackage {
        target: "server".into(),
        name: "gate-test".to_string(),
        version: "0.1.0".to_string(),
        package_version: None,
        entry: "main.wang".to_string(),
        program,
        required,
        policy,
    }
}

#[test]
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn archive_target_checked_before_source_and_native_calls() {
    use wang_core::wanglib::{open_bytes, open_bytes_for};
    let image = |target: Option<&str>, source: &str| {
        let mut header = serde_json::json!({
            "format":"wanglib/1", "abi":ABI_VERSION, "entry":"main.wang",
            "name":"demo", "version":"1", "files":[{"name":"main.wang","source":source}]
        });
        if let Some(target) = target { header["target"] = target.into(); }
        let mut bytes = b"WANGLIB\x01".to_vec();
        bytes.extend(serde_json::to_vec(&header).unwrap());
        bytes
    };
    let legacy = image(None, "fn main() {}");
    assert_eq!(open_bytes(&legacy).unwrap().target, "server");
    assert!(open_bytes_for(&legacy, "ios").is_err());
    for target in ["android", "ios"] {
        let ok = image(Some(target), "fn main() {}");
        assert_eq!(open_bytes_for(&ok, target).unwrap().target, target);
        let wrong = image(Some("server"), "not source");
        assert!(open_bytes_for(&wrong, target).err().unwrap().contains("E_ARCHIVE_TARGET"));
        let raw = image(Some(target), "fn main() { let ptr = Ptr.Null(); }");
        assert!(open_bytes_for(&raw, target).err().unwrap().contains("E_MOBILE_NATIVE"));
    }
    assert!(open_bytes(&image(Some("unknown"), "fn main() {}")).is_err());
}

fn open_policy(allow: Vec<&str>, required: &[&str]) -> Result<Vec<u8>, String> {
    let policy = ModulePolicy {
        allow: allow.iter().map(|s| s.to_string()).collect(),
        deny: Vec::new(),
        profiles: BTreeMap::new(),
    };
    let header = serde_json::json!({
        "format": "wanglib/1",
        "abi": ABI_VERSION,
        "name": "gate-archive",
        "version": "0.1.0",
        "entry": "main.wang",
        "target": "server",
        "files": [{ "name": "main.wang", "source": "fn main() { Io.Println(\"ok\"); }" }],
        "links": [],
        "required": required,
        "policy": policy,
    });
    let mut bytes = Vec::from(b"WANGLIB\x01".as_ref());
    bytes.extend_from_slice(&serde_json::to_vec(&header).unwrap());
    wang_core::wanglib::open_bytes(&bytes).map(|_| bytes)
}

#[test]
fn capability_default_policy_allows_everything() {
    let pkg = package(vec!["http".to_string()], ModulePolicy::default());
    pkg.check_capabilities(None, None)
        .expect("default policy is unrestricted");
}

#[test]
fn capability_rejects_module_not_in_allow_list() {
    let policy = ModulePolicy {
        allow: vec!["core".to_string()],
        deny: Vec::new(),
        profiles: BTreeMap::new(),
    };
    let pkg = package(vec!["gpu".to_string()], policy);
    let err = pkg
        .check_capabilities(None, None)
        .expect_err("gpu is not allowed");
    assert!(err.contains("module gpu"), "diagnostic names module: {err}");
    assert!(err.contains("profile default"), "diagnostic names profile: {err}");
}

#[test]
fn capability_host_policy_override_can_permit() {
    let baked = ModulePolicy {
        allow: vec!["core".to_string()],
        deny: Vec::new(),
        profiles: BTreeMap::new(),
    };
    let pkg = package(vec!["gpu".to_string()], baked);
    pkg.check_capabilities(Some(&ModulePolicy::default()), None)
        .expect("host unrestricted policy overrides baked snapshot");
}

#[test]
fn open_bytes_rejects_archive_with_disallowed_required_module() {
    // Hold the real builtin grant constant; only the declared extra differs.
    let err = open_policy(vec!["core", "Io"], &["gpu"])
        .expect_err("archive requiring gpu must be rejected");
    assert!(err.contains("module gpu not allowed"), "diagnostic: {err}");

    let ok = open_policy(vec!["core", "gpu", "Io"], &["gpu"]);
    assert!(ok.is_ok(), "gpu in allow list must load");
}

#[test]
fn archive_distinguishes_package_version_and_legacy_producer_version() {
    use wang_core::driver::build_script;
    use wang_core::manifest::{Manifest, Project};
    use wang_core::parser::ScriptInput;
    use wang_core::wanglib::{encode_for, open_bytes, LibHeader};

    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("versioned-probe", "metadata-probe.wang");
    manifest.package.version = "7.2.3".into();
    let project = Project {
        entry: root.join("metadata-probe.wang"),
        root,
        manifest,
        single_file: true,
    };
    let (build, _) = build_script(
        &project, None, "fn main() {}".into(), ScriptInput::None,
    ).unwrap();
    let modern = encode_for(&build, "server").unwrap();
    let mut header: LibHeader = serde_json::from_slice(&modern[8..]).unwrap();
    assert_eq!(header.abi, ABI_VERSION);
    assert_eq!(header.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(header.package_version.as_deref(), Some("7.2.3"));
    let pkg = open_bytes(&modern).unwrap();
    assert_eq!(pkg.display_version(), "7.2.3");
    assert_eq!(pkg.version, env!("CARGO_PKG_VERSION"));

    header.package_version = None;
    let mut legacy = modern[..8].to_vec();
    legacy.extend(serde_json::to_vec(&header).unwrap());
    let old = open_bytes(&legacy).unwrap();
    assert_eq!(old.package_version, None);
    assert_eq!(old.display_version(), old.version);
}

fn policy_build(
    source: &str,
    profile: Option<&str>,
) -> Result<wang_core::Build, Vec<wang_core::Diagnostic>> {
    use wang_core::driver::build_script;
    use wang_core::manifest::{Manifest, ModuleProfile, Project};
    use wang_core::parser::ScriptInput;

    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("builtin-policy", "probe.wang");
    manifest.modules.allow = vec!["Io".into(), "ToString".into()];
    manifest.modules.profiles.insert(
        "display".into(),
        ModuleProfile {
            allow: manifest.modules.allow.clone(),
            deny: vec!["ToString".into()],
        },
    );
    let project = Project {
        entry: root.join("probe.wang"),
        root,
        manifest,
        single_file: true,
    };
    build_script(&project, profile, source.into(), ScriptInput::None).map(|(build, _)| build)
}

#[test]
fn free_builtin_policy_follows_resolution_and_points_at_the_callee() {
    let source = "fn main() { Io.Println(ToString(42)); }";
    let issues = policy_build(source, Some("display"))
        .err()
        .expect("restricted check must refuse a resolved ToString");
    let denied = issues
        .iter()
        .find(|d| d.code.as_deref() == Some("E_MODULE_DENIED"))
        .expect("module diagnostic");
    assert!(denied.message.contains("ToString"));
    let span = denied.span.unwrap();
    assert_eq!(&source[span.start as usize..span.end as usize], "ToString");

    let typo = policy_build("fn main() { NotABuiltin(); }", Some("display"))
        .err()
        .unwrap();
    assert!(typo.iter().any(|d| d.message.contains("unknown function")));
    assert!(typo
        .iter()
        .all(|d| d.code.as_deref() != Some("E_MODULE_DENIED")));
}

#[test]
fn permitted_and_shadowed_builtins_round_trip_without_new_wire_requirements() {
    use wang_core::wanglib::{encode_for, open_bytes};
    use wang_core::{BufferHost, Vm};

    let ordinary = "fn main() { Io.Println(ToString(42)); }";
    let shadow = r#"fn ToString(n: int) -> string { return "local"; }
fn Math(n: int) -> string { return ToString(n); }
fn main() { Io.Println(Math(42)); }"#;
    for (source, profile, expected) in [
        (ordinary, None, "42\n"),
        (shadow, Some("display"), "local\n"),
    ] {
        let build = policy_build(source, profile).unwrap();
        let bytes = encode_for(&build, "server").unwrap();
        let package = open_bytes(&bytes).unwrap();
        assert!(package.required.is_empty());
        let mut vm = Vm::new(BufferHost::new());
        vm.set_allowed_modules(build.allowed_modules.as_ref());
        vm.load(package.program, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), expected);
    }
}

#[test]
fn archive_and_host_admission_require_actual_names_even_with_no_wire_extras() {
    use wang_core::manifest::ModuleProfile;
    use wang_core::wanglib::{encode_for, open_bytes};

    // Only encode and open an authorized program. Probe tighter policies
    // on the checked package without installing it or running any source.
    let build = policy_build("fn main() { Io.Println(ToString(42)); }", None).unwrap();
    let mut package = open_bytes(&encode_for(&build, "server").unwrap()).unwrap();
    assert!(package.required.is_empty());
    package.policy.deny.push("ToString".into());
    let error = package.check_capabilities(None, None).unwrap_err();
    assert!(
        error.contains("module ToString not allowed by profile default"),
        "{error}"
    );

    let mut host = ModulePolicy::default();
    host.profiles.insert(
        "headless".into(),
        ModuleProfile {
            allow: vec!["ToString".into()],
            ..ModuleProfile::default()
        },
    );
    let error = package
        .check_capabilities(Some(&host), Some("headless"))
        .unwrap_err();
    assert!(
        error.contains("module Io not allowed by profile headless"),
        "{error}"
    );
    package
        .check_capabilities(Some(&ModulePolicy::default()), None)
        .unwrap();
}
