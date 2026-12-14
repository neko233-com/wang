use std::sync::Arc;
use wang_core::{driver::build_sources, CheckedProject, Diagnostic};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn flat_fingerprint_is_unchanged() {
    let project = check(
        "struct Sample { id: int32; x: float32; count: int32; scale: float32; } fn main() {}",
    )
    .unwrap();
    let sample = project.value_layout("m0::Sample").unwrap();
    assert_eq!(
        sample.fingerprint(),
        "sha256:22cec7e5d790179f9055bd2516a22867a96f530063cc801343518fd5dae8fb08"
    );
    assert!(sample.fields.iter().all(|f| f.nested_layout_hash.is_none()));
}

#[test]
fn nested_fingerprint_depends_on_child_shape_not_module_order() {
    fn hash(imports: &str, first_field: &str) -> (String, String, String) {
        let project = build_sources(
            "main.wang",
            &[
                (
                    "main.wang".into(),
                    format!(
                        "{imports} struct Point {{ xy: child.Pair; z: float32; }} fn main() {{}}"
                    ),
                ),
                (
                    "pair.wang".into(),
                    format!("pub struct Pair {{ {first_field}; y: float32; }}"),
                ),
                ("spare.wang".into(), "pub fn unused() {}".into()),
            ],
        )
        .unwrap();
        let p = project.value_layout("m0::Point").unwrap();
        assert_eq!((p.size, p.align), (12, 4));
        let fields = p
            .fields
            .iter()
            .map(|f| (f.name.as_str(), f.offset, f.size, f.align))
            .collect::<Vec<_>>();
        assert_eq!(fields, [("xy", 0, 8, 4), ("z", 8, 4, 4)]);
        (
            p.fingerprint(),
            p.fields[0].type_id.clone(),
            p.fields[0].nested_layout_hash.clone().unwrap(),
        )
    }
    let a = r#"import "pair.wang" as child; import "spare.wang" as spare;"#;
    let b = r#"import "spare.wang" as spare; import "pair.wang" as child;"#;
    let xa = hash(a, "x: float32");
    let xb = hash(b, "x: float32");
    let changed = hash(a, "x: int32");
    assert_ne!(
        xa.1, xb.1,
        "test must actually perturb transient type identity"
    );
    assert_eq!(xa.0, xb.0);
    assert_eq!(xa.2, xb.2);
    assert_ne!(xa.0, changed.0);
    assert_ne!(xa.2, changed.2);
}

#[test]
fn layout_and_unsupported_contexts_fail_during_check() {
    let bad = [
        ("struct Bad { next: Bad; }", "recursive value struct layout"),
        (
            "struct Bad { next: Other; } struct Other { next: Bad; }",
            "recursive value struct layout",
        ),
        (
            "class Owner { v: int32; } struct Wrapper { v: Owner; }",
            "value struct fields",
        ),
        (
            "struct Bad { text: string; } struct Wrapper { child: Bad; }",
            "value struct fields",
        ),
        (
            "struct Pair { a: int32; b: int32; } struct Bad { a: Pair; b: Pair; c: int32; }",
            "exceeds 4 scalar leaves",
        ),
    ];
    for (decls, needle) in bad {
        let diagnostics = check(&format!("{decls} fn main() {{}}")).unwrap_err();
        assert!(
            diagnostics
                .iter()
                .any(|d| d.code.as_deref() == Some("E_VALUE_LAYOUT") && d.message.contains(needle)),
            "{decls}: {diagnostics:?}"
        );
    }
    let mut deep = "struct R1 { leaf: int32; }".to_owned();
    for i in 2..=16 {
        deep.push_str(&format!("struct R{i} {{ child: R{}; }}", i - 1));
    }
    check(&format!("{deep} fn main() {{}}")).unwrap();
    let diagnostics = check(&format!(
        "{deep} struct R17 {{ child: R16; }} fn main() {{}}"
    ))
    .unwrap_err();
    assert!(diagnostics
        .iter()
        .any(|d| d.code.as_deref() == Some("E_VALUE_LAYOUT")
            && d.message.contains("exceed 16 levels")));

    let good_types =
        "struct Pair { x: float32; y: float32; } struct Point { xy: Pair; z: float32; } ";
    let cases = [
        ("fn main(v: Point) {}", "extern, entry"),
        ("fn erase(v: Point) -> any { return v; } fn main() {}", "value struct"),
        ("fn collect(v: List<Point>) {} fn main() {}", "generic type argument"),
        ("fn collect(v: [Point]) {} fn main() {}", "arrays cannot contain"),
        ("extern \"tests.dll\" { fn send(v: Point); } fn main() {}", "extern"),
        ("async fn run() { let p = new Point { xy: new Pair { x: 0.0, y: 0.0 }, z: 0.0 }; } fn main() {}", "async bodies"),
        ("fn write(v: Point) { v.xy.x = 2.0; } fn main() {}", "readonly"),
    ];
    for (body, needle) in cases {
        let diagnostics = check(&format!("{good_types}{body}")).unwrap_err();
        assert!(
            diagnostics.iter().any(|d| d.message.contains(needle)),
            "{body}: {diagnostics:?}"
        );
    }
}
