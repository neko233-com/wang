use super::{resolve, Probe};
use crate::driver::build_sources;

const ORDERS: [&str; 2] = [
    r#"import "a.wang" as a; import "b.wang" as b;"#,
    r#"import "b.wang" as b; import "a.wang" as a;"#,
];
const CLASS: &str = "pub class Shared { units: int32; }";
const ROLE: &str = "pub interface Shared { fn quantity() -> int32; }";

#[test]
fn nominal_probe_rejects_literal_collisions_at_the_target() {
    for imports in ORDERS {
        for (a, b) in [(CLASS, CLASS), (ROLE, ROLE), (CLASS, ROLE)] {
            let source = format!(
                "{imports}\n// 中文\nfn inspect(value: any) -> bool {{ return Reflect.IsType(value, \"Shared\"); }}\nfn main() {{}}"
            );
            let diagnostics = build_sources(
                "main.wang",
                &[
                    ("main.wang".into(), source.clone()),
                    ("a.wang".into(), a.into()),
                    ("b.wang".into(), b.into()),
                ],
            )
            .unwrap_err();
            assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
            let error = &diagnostics[0];
            assert_eq!(error.code.as_deref(), Some("E_REFLECT_AMBIGUOUS_TYPE"));
            assert!(error.message.contains("Reflect.IsType"));
            let span = error.span.unwrap();
            assert_eq!(&source[span.start as usize..span.end as usize], "\"Shared\"");
        }
    }
}

#[test]
fn nominal_probe_resolves_dynamic_names_before_choosing_a_receiver() {
    for imports in ORDERS {
        for (a, b) in [(CLASS, CLASS), (ROLE, ROLE), (CLASS, ROLE)] {
            let project = build_sources(
                "main.wang",
                &[
                    ("main.wang".into(), format!("{imports} fn main() {{}}")),
                    ("a.wang".into(), a.into()),
                    ("b.wang".into(), b.into()),
                ],
            )
            .unwrap();
            let error = resolve("Shared", &project.structs, &project.interfaces).unwrap_err();
            assert_eq!(
                error,
                "ambiguous class or interface name `Shared` in Reflect.IsType"
            );
        }
    }
}

#[test]
fn nominal_probe_matches_checked_keys_not_shared_shapes() {
    let project = build_sources(
        "main.wang",
        &[
            (
                "main.wang".into(),
                include_str!("../../../../../tests/fixtures/reflect-nominal-probe/main.wang").into(),
            ),
            (
                "bids.wang".into(),
                include_str!("../../../../../tests/fixtures/reflect-nominal-probe/bids.wang").into(),
            ),
            (
                "asks.wang".into(),
                include_str!("../../../../../tests/fixtures/reflect-nominal-probe/asks.wang").into(),
            ),
        ],
    )
    .unwrap();
    let lookup = |name: &str| resolve(name, &project.structs, &project.interfaces);
    let bid = lookup("Bid").unwrap().unwrap();
    let ask = lookup("Ask").unwrap().unwrap();
    let orders: Vec<_> = project
        .structs
        .values()
        .filter(|s| s.name == "Order")
        .collect();
    assert_eq!(orders.len(), 2);
    assert_ne!(orders[0].key, orders[1].key);
    assert!(!Probe::Class(&orders[0].key).matches(orders[1]));
    assert!(lookup("Order").is_err());
    assert!(lookup("Missing").unwrap().is_none());
    assert!(lookup(&orders[0].key).unwrap().is_none());
    assert_ne!(bid.matches(orders[0]), bid.matches(orders[1]));
    for order in orders {
        assert_ne!(bid.matches(order), ask.matches(order));
        assert!(!lookup("Quote").unwrap().unwrap().matches(order));
        assert!(Probe::Class(&order.key).matches(order));
    }
}
