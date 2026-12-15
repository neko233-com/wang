//! Only resolve and project; no ambiguous selector is executed.
use super::*;
use crate::ast::{Expr, ExprKind, StrSeg};
use crate::driver::build_sources;
use crate::reflection::{project, Answer};
use std::collections::BTreeSet;

const ORDERS: [&str; 2] = [
    r#"import "left.wang" as left; import "right.wang" as right;"#,
    r#"import "right.wang" as right; import "left.wang" as left;"#,
];
const LEFT: &str = r#"@entity("left") pub class Cell { a: int32; }"#;
const RIGHT: &str = r#"@label("right") pub class Cell { b: int32; }"#;

#[test]
fn class_metadata_literals_reject_before_annotation_filters() {
    for imports in ORDERS {
        for (op, tail) in [
            ("Kind", ""),
            ("Annotations", ""),
            ("Has", r#", "entity""#),
            ("Get", r#", "missing", "value""#),
        ] {
            for target in ["Cell", "type:Cell"] {
                let source = format!(
                    "{imports}\n// 元数据\nfn main() {{ let row = Reflect.{op}(\"{target}\"{tail}); }}"
                );
                let errors = build_sources("main.wang", &[
                    ("main.wang".into(), source.clone()),
                    ("left.wang".into(), LEFT.into()),
                    ("right.wang".into(), RIGHT.into()),
                ]).unwrap_err();
                assert_eq!(errors.len(), 1, "{errors:?}");
                let e = &errors[0];
                assert_eq!(e.code.as_deref(), Some("E_REFLECT_AMBIGUOUS_TYPE"));
                assert!(e.message.contains(&format!("Reflect.{op}")));
                let span = e.span.unwrap();
                assert_eq!(&source[span.start as usize..span.end as usize], format!("\"{target}\""));
            }
        }
    }
}

fn text(value: &str) -> Expr {
    Expr { id: 1, kind: ExprKind::Str(vec![StrSeg::Text(value.into())]), span: Default::default() }
}

#[test]
fn class_metadata_exact_and_prefixed_targets_do_not_fall_through() {
    for imports in ORDERS {
        let p = build_sources("main.wang", &[
            ("main.wang".into(), format!(r#"{imports}
                import "globals.wang" as globals;
                @route("handler") fn Cell() {{}}
                fn main() {{}}"#)),
            ("left.wang".into(), LEFT.into()),
            ("right.wang".into(), RIGHT.into()),
            ("globals.wang".into(), r#"@scope("config") var Cell: int32 = 0;"#.into()),
        ]).unwrap();
        let meta = &p.reflection;
        for target in ["Cell", "type:Cell"] {
            assert_eq!(meta.declaration(target).err(), Some(AMBIGUOUS_CLASS_TARGET));
            assert!(meta.find_type(target).is_none());
            assert!(meta.target_annotations(target).is_none());
            assert_eq!(meta.kind_of(target), "");
            assert!(!meta.has(target, "route"));
            assert_eq!(meta.get(target, "scope", "value"), "");
        }
        for (target, kind, tag, answer) in [
            ("fn:Cell", "fn", "route", "handler"),
            ("global:Cell", "global", "scope", "config"),
        ] {
            assert_eq!(meta.kind_of(target), kind);
            assert_eq!(meta.get(target, tag, "value"), answer);
            let plan = project(&p, "Reflect.Get", &[text(target), text(tag), text("value")]).unwrap();
            assert!(plan.ambiguous_targets.is_empty());
            assert_eq!(plan.constant(), Some(&Answer::Text(answer.into())));
            assert_eq!(plan.sources.len(), 1);
        }
        assert_eq!(meta.types.len(), 2);
        for ty in &meta.types {
            let (tag, answer) = if ty.fields[0].name == "a" { ("entity", "left") } else { ("label", "right") };
            for target in [ty.key.clone(), format!("type:{}", ty.key)] {
                assert_eq!(meta.kind_of(&target), "type");
                assert_eq!(meta.get(&target, tag, "value"), answer);
                let plan = project(&p, "Reflect.Get", &[text(&target), text(tag), text("value")]).unwrap();
                assert_eq!(plan.constant(), Some(&Answer::Text(answer.into())));
            }
        }
    }
}

#[test]
fn class_metadata_dynamic_empty_rows_retain_only_participating_classes() {
    let p = build_sources("main.wang", &[
        ("main.wang".into(), include_str!("../../../../../tests/fixtures/class-metadata.wang").into()),
        ("reflect-distinct-classes/left.wang".into(),
            include_str!("../../../../../tests/fixtures/reflect-distinct-classes/left.wang").into()),
        ("reflect-distinct-classes/right.wang".into(),
            include_str!("../../../../../tests/fixtures/reflect-distinct-classes/right.wang").into()),
    ]).unwrap();
    let meta = &p.reflection;
    assert_eq!(meta.annotation_names("type:Report"), vec!["entity", "entity"]);
    assert_eq!(meta.get("Report", "entity", "+001"), "units");
    assert_eq!(meta.get("Missing", "entity", "value"), "");
    let name = Expr { id: 0, kind: ExprKind::Ident("name".into()), span: Default::default() };
    let plan = project(&p, "Reflect.Has", &[name.clone(), text("absent")]).unwrap();
    assert!(plan.rows.is_empty());
    assert!(plan.constant().is_none());
    assert_eq!(plan.ambiguous_targets, BTreeSet::from(["Cell".into(), "type:Cell".into()]));
    assert_eq!(plan.sources.len(), 2);
    assert!(plan.sources.iter().all(|s| s.kind == "type" && s.key.ends_with("::Cell")));
    let kinds = project(&p, "Reflect.Kind", &[name]).unwrap();
    assert_eq!(kinds.ambiguous_targets, plan.ambiguous_targets);
    assert!(kinds.rows.iter().all(|row| !plan.ambiguous_targets.contains(&row.selectors[0])));
    assert!(kinds.rows.iter().any(|row| row.selectors[0] == "fn:Cell" && row.answer == Answer::Text("fn".into())));
}
