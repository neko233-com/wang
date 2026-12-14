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
    let err = open_policy(vec!["core"], &["gpu"])
        .expect_err("archive requiring gpu must be rejected");
    assert!(err.contains("module gpu not allowed"), "diagnostic: {err}");

    let ok = open_policy(vec!["core", "gpu"], &["gpu"]);
    assert!(ok.is_ok(), "gpu in allow list must load");
}
