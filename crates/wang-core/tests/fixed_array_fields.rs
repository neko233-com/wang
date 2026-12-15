use std::sync::Arc;
use wang_core::{checker::Res, driver::build_sources, CheckedProject, Diagnostic};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn exact_field_shape_and_checked_index_identity() {
    let p = check(include_str!(
        "../../../tests/fixed-value-array-fields.test.wang"
    ))
    .unwrap();
    let row = p.value_layout("m0::Row").unwrap();
    assert_eq!((row.size, row.align), (12, 4));
    assert_eq!((row.fields[0].offset, row.fields[0].size), (0, 8));
    assert_eq!(row.fields[0].type_id, "fixed-array<float32,2>");
    assert_eq!(row.fields[1].offset, 8);
    assert_eq!(p.value_layout("m0::Packet").unwrap().fields[1].offset, 4);
    assert!(p
        .resolutions
        .iter()
        .any(|r| matches!(r, Res::FixedFieldIndex { lane: 0 })));
    assert!(p
        .resolutions
        .iter()
        .any(|r| matches!(r, Res::FixedFieldIndex { lane: 1 })));

    let a = check("struct row { xy: [int32; 2]; tag: int32; } fn main() {}").unwrap();
    let b = check("struct row { xy: [float32; 2]; tag: int32; } fn main() {}").unwrap();
    assert_ne!(
        a.value_layout("m0::row").unwrap().fingerprint(),
        b.value_layout("m0::row").unwrap().fingerprint()
    );
}

#[test]
fn rejects_layout_escape_and_invalid_array_operations() {
    let prefix = "struct Row { xy: [float32; 2]; layer: int32; } ";
    let cases=[
        ("struct Bad { values: [int32; 0]; }", "E_FIXED_ARRAY_LENGTH"),
        ("struct Bad { values: [int32; 5]; }", "E_FIXED_ARRAY_LENGTH"),
        ("struct Bad { values: [int32; 4]; marker: int32; }", "E_VALUE_LAYOUT"),
        ("struct Bad { values: [string; 2]; }", "E_FIXED_ARRAY_ELEMENT"),
        ("struct Bad { values: [[int32; 2]; 2]; }", "E_FIXED_ARRAY_ELEMENT"),
        ("class Bad { values: [float32; 2]; }", "E_FIXED_ARRAY_CONTEXT"),
        ("fn bad(values: [int32; 2]) {}", "E_FIXED_ARRAY_CONTEXT"),
        ("let bad: [int32; 2] = [1, 2];", "E_FIXED_ARRAY_CONTEXT"),
        ("fn bad(r: Row) { let all = r.xy; }", "E_FIXED_ARRAY_CONTEXT"),
        ("fn bad(r: Row) -> any { return r.xy; }", "E_FIXED_ARRAY_CONTEXT"),
        ("fn bad(r: Row) { r.xy[0] = 3.0; }", "E_FIXED_ARRAY_CONTEXT"),
        ("fn bad(r: Row, i: int64) { Io.Println(r.xy[i]); }", "E_FIXED_ARRAY_INDEX"),
        ("fn bad(r: Row, i: uint32) { Io.Println(r.xy[i]); }", "E_FIXED_ARRAY_INDEX"),
        ("fn bad(r: Row, i: string) { Io.Println(r.xy[i]); }", "E_FIXED_ARRAY_INDEX"),
        ("fn bad(r: Row) { Io.Println(r.xy[-1]); }", "E_FIXED_ARRAY_INDEX"),
        ("fn bad(r: Row) { Io.Println(r.xy[2]); }", "E_FIXED_ARRAY_INDEX"),
        ("fn bad(r: Row) { Io.Println(r.xy[1.0 + 0.0]); }", "E_FIXED_ARRAY_INDEX"),
        ("fn bad() -> Row { return new Row { xy: [1.0], layer: 1 }; }", "E_FIXED_ARRAY_INIT"),
        ("fn bad() -> Row { return new Row { xy: [true, 1.0], layer: 1 }; }", "type mismatch"),
        ("fn bad() -> Row { let var_len: [float32] = [1.0, 2.0]; return new Row { xy: var_len, layer: 1 }; }", "E_FIXED_ARRAY_INIT"),
        ("async fn bad() { let r = new Row { xy: [1.0, 2.0], layer: 1 }; }", "E_FIXED_ARRAY_CONTEXT"),
    ];
    for (decls, diag) in cases {
        let errors = check(&format!("{prefix}{decls} fn main() {{}}")).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|d| d.code.as_deref() == Some(diag) || d.message.contains(diag)),
            "{decls}: {errors:?}"
        );
    }
    check("fn main() { let still_dynamic: [int32] = [1, 2, 3]; let at = 1; AssertEq(still_dynamic[at], 2); }").unwrap();
}
