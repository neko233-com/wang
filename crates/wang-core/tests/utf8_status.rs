use wang_core::{driver::build_sources, Span};

#[test]
fn utf8_status_requires_concrete_owned_bytes() {
    let valid = r#"fn read(owner: bytes) -> bool {
        return Bytes.IsValidUtf8(owner);
    } fn main() { Assert(Bytes.IsValidUtf8(b"")); }"#;
    build_sources("main.wang", &[("main.wang".into(), valid.into())]).unwrap();

    for ty in ["any", "memview", "string"] {
        let source = format!(
            "fn read(owner: {ty}) -> bool {{ return Bytes.IsValidUtf8(owner); }}"
        );
        let at = source.rfind("owner").unwrap();
        let errors =
            build_sources("main.wang", &[("main.wang".into(), source)]).unwrap_err();
        assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_UTF8_STATUS_OPERAND")
            && d.span == Some(Span::new(at, at + "owner".len()))), "{errors:?}");
    }

    for args in ["", "b\"a\", b\"b\""] {
        let source = format!("fn main() {{ Assert(Bytes.IsValidUtf8({args})); }}");
        let errors =
            build_sources("main.wang", &[("main.wang".into(), source)]).unwrap_err();
        assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_UTF8_STATUS_OPERAND")), "{errors:?}");
    }
}


#[test]
fn utf8_status_respects_existing_bytes_capability() {
    use std::path::PathBuf;
    use wang_core::{driver::build_script, manifest::{Manifest, Project}, parser::ScriptInput};

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("utf8-status-policy", "main.wang");
    manifest.modules.allow = vec!["Bytes".into()];
    let mut project = Project { entry: root.join("main.wang"), root, manifest, single_file: true };
    let source = r#"fn read(data: bytes) -> bool { return Bytes.IsValidUtf8(data); } fn main() {}"#;
    build_script(&project, None, source.into(), ScriptInput::None)
        .unwrap_or_else(|errors| panic!("Bytes-only positive fixture: {errors:?}"));
    project.manifest.modules.deny = vec!["Bytes".into()];
    let errors = build_script(&project, None, source.into(), ScriptInput::None)
        .err().expect("UTF-8 status must use the existing Bytes policy");
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")
        && d.message.contains("Bytes")), "{errors:?}");
}
