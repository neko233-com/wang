//! Checker, metadata and projection only. Rejected selectors are not executed.
use super::*;
use crate::ast::{Expr, ExprKind, StrSeg};
use crate::driver::build_sources;
use crate::reflection::{project, Answer};

const ORDERS: [&str; 2] = [
    r#"import "left.wang" as left; import "right.wang" as right;"#,
    r#"import "right.wang" as right; import "left.wang" as left;"#,
];
const LEFT: &str = include_str!("../../../../../tests/fixtures/reflect-distinct-classes/left.wang");
const RIGHT: &str = include_str!("../../../../../tests/fixtures/reflect-distinct-classes/right.wang");

#[test]
fn field_target_literals_reject_before_field_and_annotation_filters() {
    for imports in ORDERS {
        for other in [LEFT, RIGHT] {
            for (op, args) in [
                ("Fields", ""),
                ("FieldType", r#", "a""#),
                ("FieldAnnotations", r#", "absent""#),
                ("FieldGet", r#", "a", "missing", "0""#),
            ] {
                for target in ["Cell", "type:Cell"] {
                    let src = format!(
                        "{imports}\n// 元数据\nfn main() {{ let v = Reflect.{op}(\"{target}\"{args}); }}"
                    );
                    let errors = build_sources("main.wang", &[
                        ("main.wang".into(), src.clone()),
                        ("left.wang".into(), LEFT.into()),
                        ("right.wang".into(), other.into()),
                    ]).unwrap_err();
                    assert_eq!(errors.len(), 1, "{errors:?}");
                    let e = &errors[0];
                    assert_eq!(e.code.as_deref(), Some("E_REFLECT_AMBIGUOUS_TYPE"));
                    assert!(e.message.contains(&format!("Reflect.{op}")));
                    let span = e.span.unwrap();
                    assert_eq!(&src[span.start as usize..span.end as usize], format!("\"{target}\""));
                }
            }
        }
    }
}

#[test]
fn field_target_exact_keys_select_their_own_declarations() {
    let project = build_sources("main.wang", &[
        ("main.wang".into(), include_str!("../../../../../tests/fixtures/field-metadata.wang").into()),
        ("reflect-distinct-classes/left.wang".into(), LEFT.into()),
        ("reflect-distinct-classes/right.wang".into(), RIGHT.into()),
    ]).unwrap();
    let meta = &project.reflection;
    for target in ["Cell", "type:Cell"] {
        assert_eq!(meta.field_target(target).unwrap_err(), AMBIGUOUS_FIELD_TARGET);
        assert!(meta.fields_of(target).is_empty());
        assert!(meta.field_type_of(target, "a").is_empty());
    }
    let mut names = BTreeSet::new();
    for ty in meta.types.iter().filter(|ty| ty.name == "Cell") {
        let fields = meta.fields_of(&ty.key);
        assert_eq!(fields, meta.fields_of(&format!("type:{}", ty.key)));
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0], ty.fields[0].name);
        names.insert(fields[0].clone());
    }
    assert_eq!(names, BTreeSet::from(["a".to_owned(), "b".to_owned()]));
    assert_eq!(meta.fields_of("type:Summary"), vec!["count"]);
    assert_eq!(meta.field_annotations("Summary", "count"), vec!["column"]);
    assert_eq!(meta.field_get("Summary", "count", "column", "+001"), "units");
    assert!(meta.field_target("Missing").unwrap().names().is_empty());
}

#[test]
fn field_target_templates_do_not_collide_with_instances_or_value_layouts() {
    let source = r#"
        import "other.wang" as other;
        class Cell<T> { readonly value: T; }
        fn main() {
            let cell = new Cell { value: 42 };
            let names = Reflect.Fields("type:Cell");
        }
    "#;
    let p = build_sources("main.wang", &[
        ("main.wang".into(), source.into()),
        ("other.wang".into(), "pub struct Cell { number: int32; }".into()),
    ]).unwrap();
    assert!(p.structs.values().any(|s| s.generic_instance.is_some()));
    assert!(p.structs.values().any(|s| s.name == "Cell" && s.is_value));
    assert_eq!(p.reflection.fields_of("Cell"), vec!["value"]);
    assert!(conflicts(&p.reflection.types, None).is_empty());
}

#[test]
fn field_target_projection_keeps_both_dependencies_even_for_empty_answers() {
    for imports in ORDERS {
        let p = build_sources("main.wang", &[
            ("main.wang".into(), format!("{imports} fn main() {{}}")),
            ("left.wang".into(), LEFT.into()),
            ("right.wang".into(), RIGHT.into()),
        ]).unwrap();
        let dynamic = Expr { id: 0, kind: ExprKind::Ident("target".into()), span: Default::default() };
        let text = |s: &str| Expr {
            id: 1, kind: ExprKind::Str(vec![StrSeg::Text(s.into())]), span: Default::default(),
        };
        let empty = project(&p, "Reflect.FieldType", &[dynamic.clone(), text("absent")]).unwrap();
        assert!(empty.rows.is_empty());
        assert_eq!(empty.ambiguous_targets, BTreeSet::from(["Cell".into(), "type:Cell".into()]));
        assert_eq!(empty.dynamic, vec![0]);
        assert!(empty.constant().is_none());
        let fields = project(&p, "Reflect.Fields", &[dynamic]).unwrap();
        assert_eq!(fields.ambiguous_targets, empty.ambiguous_targets);
        assert_eq!(fields.sources, empty.sources);
        assert_eq!(fields.sources.len(), 2);
        assert_eq!(fields.rows.len(), 4);
        for source in &fields.sources {
            for target in [source.key.clone(), format!("type:{}", source.key)] {
                let fixed = project(&p, "Reflect.Fields", &[text(&target)]).unwrap();
                assert!(fixed.ambiguous_targets.is_empty());
                assert_eq!(fixed.constant(), Some(&Answer::Names(p.reflection.fields_of(&target))));
                assert!(fields.rows.iter().any(|row| row.selectors.len() == 1 && row.selectors[0] == target
                    && Some(&row.answer) == fixed.constant()));
            }
        }
        let absent = project(&p, "Reflect.Fields", &[text("Missing")]).unwrap();
        assert_eq!(absent.constant(), Some(&Answer::Names(Vec::new())));
        assert!(absent.sources.is_empty());
    }
}
