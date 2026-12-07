use wang_core::source::{Diagnostic, SourceFile, Span};

#[test]
fn json_line_is_deterministic_and_carries_location() {
    let file = SourceFile::new("main.wang", "let v = json.parse(x);\n");
    let diag = Diagnostic::error_code(
        Some(file.clone()),
        Span::new(8, 12),
        "E_MODULE_DENIED",
        "builtin module `json` is disabled",
    )
    .with_note("allowed modules: core");

    let first = diag.json_line();
    let second = diag.json_line();
    // Same input must serialize byte-identically twice (deterministic).
    assert_eq!(first, second);

    let value: serde_json::Value = serde_json::from_str(&first).expect("valid JSON");
    assert_eq!(value["code"], serde_json::json!("E_MODULE_DENIED"));
    assert_eq!(value["severity"], serde_json::json!("error"));
    assert_eq!(value["file"], serde_json::json!("main.wang"));
    assert_eq!(value["line"], serde_json::json!(1));
    assert_eq!(value["column"], serde_json::json!(9));
    assert_eq!(value["end_line"], serde_json::json!(1));
    assert_eq!(value["end_column"], serde_json::json!(13));
    assert_eq!(
        value["notes"],
        serde_json::json!(["allowed modules: core"])
    );
}

#[test]
fn json_line_plain_diagnostic_has_null_location() {
    let diag = Diagnostic::error_plain("boom");
    let value: serde_json::Value =
        serde_json::from_str(&diag.json_line()).expect("valid JSON");
    assert!(value["code"].is_null());
    assert!(value["file"].is_null());
    assert!(value["line"].is_null());
}
