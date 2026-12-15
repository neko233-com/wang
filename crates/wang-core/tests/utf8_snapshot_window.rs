use wang_core::{driver::build_sources, Span};

#[test]
fn utf8_snapshot_requires_concrete_bytes_and_signed_bounds() {
    for (params, args, operand) in [
        ("owner: any", "owner, 0, 1", "owner"),
        ("owner: memview", "owner, 0, 1", "owner"),
        ("owner: bytes, limit: uint64", "owner, 0, limit", "limit"),
        ("owner: bytes, limit: any", "owner, limit, 1", "limit"),
    ] {
        let source =
            format!("fn read({params}) -> string {{ return Bytes.SnapshotUtf8Window({args}); }}");
        let from = source.rfind(operand).unwrap();
        let errors = build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
        assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_UTF8_SNAPSHOT_OPERAND")
            && d.span == Some(Span::new(from, from + operand.len()))), "{errors:?}");
    }
}

#[test]
fn utf8_snapshot_stays_inside_existing_bytes_capability() {
    use std::path::PathBuf;
    use wang_core::{driver::build_script, manifest::{Manifest, Project}, parser::ScriptInput};

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("utf8-snapshot-policy", "main.wang");
    manifest.modules.allow = vec!["Bytes".into()];
    let mut project = Project {
        entry: root.join("main.wang"), root, manifest, single_file: true,
    };
    let source = "fn read(data: bytes, start: int32, end: int64) -> string {
        return Bytes.SnapshotUtf8Window(data, start, end);
    } fn main() {}";
    assert!(build_script(&project, None, source.into(), ScriptInput::None).is_ok());
    project.manifest.modules.deny = vec!["Bytes".into()];
    let errors = build_script(&project, None, source.into(), ScriptInput::None)
        .err().expect("the snapshot must use the existing Bytes policy");
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")
        && d.message.contains("Bytes")), "{errors:?}");
}
