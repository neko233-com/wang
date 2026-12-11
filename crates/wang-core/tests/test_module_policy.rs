use wang_core::manifest::{ModulePolicy, ModuleProfile};

fn demo_policy() -> ModulePolicy {
    ModulePolicy {
        allow: vec!["core".to_string(), "http".to_string(), "json".to_string()],
        deny: vec!["gpu".to_string()],
        profiles: [(
            "server".to_string(),
            ModuleProfile {
                allow: vec![
                    "core".to_string(),
                    "http".to_string(),
                    "db".to_string(),
                    "otel".to_string(),
                ],
                deny: Vec::new(),
            },
        )]
        .into_iter()
        .collect(),
    }
}

#[test]
fn base_profile_allow_deny_and_unset() {
    let policy = demo_policy();
    assert!(policy.is_allowed("core", None));
    assert!(policy.is_allowed("http", None));
    assert!(policy.is_allowed("json", None));
    // Explicit deny wins.
    assert!(!policy.is_allowed("gpu", None));
    // Anything not listed in allow is disabled.
    assert!(!policy.is_allowed("db", None));
    assert!(!policy.is_allowed("unknown", None));
}

#[test]
fn named_profile_replaces_allow_and_unions_deny() {
    let policy = demo_policy();
    assert!(policy.is_allowed("core", Some("server")));
    assert!(policy.is_allowed("http", Some("server")));
    assert!(policy.is_allowed("db", Some("server")));
    assert!(policy.is_allowed("otel", Some("server")));
    // Server profile does not re-list json, so it drops out of the allow set.
    assert!(!policy.is_allowed("json", Some("server")));
    // Base deny still applies under the profile.
    assert!(!policy.is_allowed("gpu", Some("server")));
}

#[test]
fn unknown_profile_falls_back_to_base() {
    let policy = demo_policy();
    assert!(policy.is_allowed("json", Some("web")));
    assert!(!policy.is_allowed("gpu", Some("web")));
}

#[test]
fn empty_policy_is_open_default() {
    let policy = ModulePolicy::default();
    assert!(policy.is_default());
    assert!(policy.is_allowed("anything", None));
}

#[test]
fn effective_deny_unions_base_and_profile() {
    let policy = demo_policy();
    let base = policy.effective_deny(None);
    assert!(base.contains("gpu"));
    assert!(!base.contains("db"));
    let server = policy.effective_deny(Some("server"));
    assert!(server.contains("gpu"));
    // The base deny stays active under the profile.
    assert!(server.contains("gpu"));
}

#[test]
fn deny_beats_allow_within_same_list() {
    let policy = ModulePolicy {
        allow: vec!["http".to_string(), "gpu".to_string()],
        deny: vec!["gpu".to_string()],
        profiles: Default::default(),
    };
    assert!(!policy.is_allowed("gpu", None));
    assert!(policy.is_allowed("http", None));
}
