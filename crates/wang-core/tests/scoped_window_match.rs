use wang_core::{checker::Res, driver::build_sources, BufferHost, Span, Vm};

const SOURCE: &str = include_str!("../../../tests/f2-scoped-window-match.test.wang");

#[test]
fn scoped_window_match_calls_the_checked_readers_and_retains_control_flow_order() {
    let project = build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let targets = project
        .resolutions
        .iter()
        .filter_map(|resolution| match resolution {
            Res::ReadWindow { module, reader } if *module == project.entry => Some(reader.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(targets.len(), 12);
    assert_eq!(
        targets
            .iter()
            .filter(|&&name| name == "read_action")
            .count(),
        8
    );
    assert_eq!(
        targets
            .iter()
            .filter(|&&name| name == "read_unsigned")
            .count(),
        2
    );
    assert_eq!(
        targets
            .iter()
            .filter(|&&name| name == "read_boolean")
            .count(),
        2
    );
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "65\n69\n-1\n0\n");
}

#[test]
fn scoped_window_match_checks_each_syntactic_arm_not_just_live_ones() {
    let prefix = r#"
var outside: int32 = 4;
fn delegate(w: memview) -> int32 { return w.Get(0); }
"#;
    let caller = r#"fn main() { let owner = b"DA"; Bytes.WithReadWindow(owner, 0, 2, reader); }"#;
    for (matched, offender) in [
        ("match (outside) { 1 => w[0], _ => 0 }", "outside)"),
        (
            "match (w[0]) { 0 if (false && outside > 0) => 4, _ => 1 }",
            "outside >",
        ),
        (
            "match (w[0]) { 0 if (false) => delegate(w), _ => 1 }",
            "delegate(w)",
        ),
        (
            "match (w[0]) { 0 if (false) => w.Sub(0, 1).Get(0), _ => 1 }",
            "w.Sub(0, 1).Get(0)",
        ),
        ("match (w[0]) { 68 => 4, _ => outside }", "outside }"),
        (
            "match (w.Len() > 0) { true => 4, false => 1 }",
            "match (w.Len() > 0) { true => 4, false => 1 }",
        ),
        (
            "match (\"go\") { \"go\" => 4, _ => 1 }",
            "match (\"go\") { \"go\" => 4, _ => 1 }",
        ),
    ] {
        let source =
            format!("{prefix} fn reader(w: memview) -> int32 {{ return {matched}; }} {caller}");
        let begin = source.rfind(offender).unwrap();
        let expected = Span::new(begin, begin + offender.len());
        let diagnostics =
            build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
        assert!(
            diagnostics.iter().any(|d| {
                d.code.as_deref() == Some("E_READ_WINDOW_READER")
                    && d.span.is_some_and(|span| {
                        span.start == expected.start && span.end <= expected.end
                    })
            }),
            "{source}: {diagnostics:?}"
        );
    }
}

#[test]
fn admitted_reader_does_not_relax_owner_provenance_or_expose_a_view() {
    let shape = r#"
fn reader(w: memview) -> int32 {
    return match (w[0]) { 68 => 4, _ => 0 };
}
"#;
    for exposure in ["let alias = owner;", "let alias = owner.View();"] {
        let source = format!(
            r#"{shape} fn main() {{ let owner = b"DA"; {exposure} Bytes.WithReadWindow(owner, 0, 2, reader); }}"#
        );
        let diagnostics = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap_err();
        assert!(
            diagnostics
                .iter()
                .any(|d| d.code.as_deref() == Some("E_READ_WINDOW_OWNER")),
            "{diagnostics:?}"
        );
    }
}
