use std::collections::BTreeMap;

use wang_core::driver::build_sources;
use wang_core::manifest::ModulePolicy;
use wang_core::wanglib::{LibPackage, ABI_VERSION};

fn package(required: Vec<String>, policy: ModulePolicy) -> LibPackage {
    let program = build_sources(
        "main.wang",
        &[("main.wang".to_string(), "fn main() { io.println(\"ok\"); }".to_string())],
    )
    .expect("fixture must compile");
    LibPackage {
        name: "gate-test".to_string(),
        version: "0.1.0".to_string(),
        entry: "main.wang".to_string(),
        program,
        required,
        policy,
    }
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
        "files": [{ "name": "main.wang", "source": "fn main() { io.println(\"ok\"); }" }],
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
