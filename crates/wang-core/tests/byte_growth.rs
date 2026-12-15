//! Checker-only tests: no source from this module is executed.
use std::sync::Arc;
use wang_core::{
    ast::Expr, checker::Res, driver::build_sources,
    ir::{executable_body, Statement},
    ownership, CheckedProject, Diagnostic,
};

fn check(src: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), src.into())])
}

fn reject(src: &str, code: &str, token: Option<&str>) {
    let errors = check(src).expect_err(src);
    let error = errors.iter().find(|e| e.code.as_deref() == Some(code))
        .unwrap_or_else(|| panic!("expected {code}: {src}: {errors:?}"));
    if let Some(token) = token {
        let span = error.span.unwrap();
        let text = &error.file.as_ref().unwrap().text;
        assert_eq!(&text[span.start as usize..span.end as usize], token);
    }
}

fn calls(project: &CheckedProject) -> Vec<&Expr> {
    let worker = &project.functions[&format!("m{}::exercise_growth", project.entry)];
    executable_body(project, worker).unwrap().unwrap().instructions.iter()
        .filter_map(|i| match &i.op {
            Statement::Bind { init, .. } if matches!(&project.resolutions[init.id as usize],
                Res::Builtin { name } if name == "Bytes.TryGrow") => Some(init),
            _ => None,
        })
        .collect()
}

#[test]
fn growth_authority_is_private_to_each_checked_body_and_not_its_numeric_ids() {
    let source = include_str!("../../../tests/bytes-grow.test.wang");
    let p = check(source).unwrap();
    let q = check(source).unwrap();
    assert!(ownership::check(&p).is_empty());
    let sites = calls(&p);
    assert_eq!(sites.len(), 4);
    let fresh = calls(&q);
    assert_eq!(sites.len(), fresh.len());
    for (site, other) in sites.into_iter().zip(fresh) {
        assert_eq!(site.id, other.id);
        assert!(p.is_checked_byte_grow(p.entry, site));
        assert!(!p.is_checked_byte_grow(p.entry + 1, site));
        let detached = (*site).clone();
        assert!(!p.is_checked_byte_grow(p.entry, &detached));
        assert!(!q.is_checked_byte_grow(q.entry, site));
        assert!(q.is_checked_byte_grow(q.entry, other));
    }
}

#[test]
fn growth_rejects_exposure_even_when_the_other_binding_goes_out_of_scope() {
    for expose in [
        "let raw = data.View();",
        "let part = data.View().Sub(0, 1);",
        "let alias = data;",
        "let erased: any = data;",
        "observe(data);",
        "let holder = new Holder { value: data };",
        "if (flag) { let prior = data.View(); }",
        "while (flag) { let prior = data; break; }",
    ] {
        reject(&format!(
            "class Holder {{ value: byte[]; }} fn observe(b: byte[]) {{}} \
             fn f(flag: bool) {{ let data = Bytes.New(2); {expose} \
             let ok = Bytes.TryGrow(data, 4); }}"
        ), "E_BYTES_GROW_OWNER", Some("data"));
    }
}

#[test]
fn growth_requires_a_direct_immutable_new_not_an_arbitrary_byte_owner() {
    for source in [
        r#"fn f() { let b = b"AB"; let ok = Bytes.TryGrow(b, 5); }"#,
        "fn f(b: byte[]) { let ok = Bytes.TryGrow(b, 5); }",
        "fn f() { var b = Bytes.New(2); let ok = Bytes.TryGrow(b, 5); }",
        "fn f() { let b: any = Bytes.New(2); let ok = Bytes.TryGrow(b, 5); }",
        "fn f() { let original = Bytes.New(2); let b = original; let ok = Bytes.TryGrow(b, 5); }",
        "fn make() -> byte[] { return Bytes.New(2); } fn f() { let b = make(); let ok = Bytes.TryGrow(b, 5); }",
    ] {
        reject(source, "E_BYTES_GROW_OWNER", Some("b"));
    }
}

#[test]
fn growth_requires_a_synchronous_standalone_bool_binding_and_settled_int32_length() {
    for source in [
        "async fn f() { let b = Bytes.New(2); let ok = Bytes.TryGrow(b, 5); }",
        "fn f() { let b = Bytes.New(2); if (true) { let ok = Bytes.TryGrow(b, 5); } }",
        "fn f() { let b = Bytes.New(2); var ok = Bytes.TryGrow(b, 5); }",
        "fn f() { let b = Bytes.New(2); Assert(Bytes.TryGrow(b, 5)); }",
        "fn f() -> bool { let b = Bytes.New(2); return Bytes.TryGrow(b, 5); }",
    ] {
        reject(source, "E_BYTES_GROW_SITE", None);
    }
    for source in [
        "fn f(n: int64) { let b = Bytes.New(2); let ok = Bytes.TryGrow(b, n); }",
        "fn f() { let b = Bytes.New(2); let ok = Bytes.TryGrow(b, b.Len() + 1); }",
    ] {
        reject(source, "E_BYTES_GROW_LENGTH", None);
    }
}

#[test]
fn growth_uses_resolution_not_the_spelling_of_a_user_function() {
    let project = build_sources("main.wang", &[
        ("main.wang".into(), r#"import "other.wang" as Bytes;
            fn main() { let ok = Bytes.TryGrow(1, 2); }"#.into()),
        ("other.wang".into(), "pub fn TryGrow(a: int32, b: int32) -> bool { return a < b; }".into()),
    ]).unwrap();
    let worker = &project.functions[&project.main_key().unwrap()];
    let body = executable_body(&project, worker).unwrap().unwrap();
    let Statement::Bind { init, .. } = &body.instructions[0].op else { panic!("missing let") };
    assert!(matches!(&project.resolutions[init.id as usize], Res::Fn { name, .. } if name == "TryGrow"));
    assert!(!project.is_checked_byte_grow(project.entry, init));
}

#[test]
fn resolved_simd_packet_keeps_growth_and_scoped_window_authority() {
    let source = include_str!("../../../tests/f2-simd-owned-packet.test.wang");
    let project = check(source).expect("no SIMD operation publishes the packet owner");
    let function = &project.functions[&format!("m{}::encode_packet", project.entry)];
    let body = executable_body(&project, function).unwrap().unwrap();
    let authority_sites = body.executable_prefix().iter().filter_map(|statement| {
        let Statement::Bind { init, .. } = &statement.op else { return None };
        match &project.resolutions[init.id as usize] {
            Res::Builtin { name } if name == "Bytes.TryGrow" => Some(("grow", init)),
            Res::WriteWindow { module, writer }
                if *module == project.entry && writer == "fill_stamp" => Some(("write", init)),
            Res::ReadWindow { module, reader }
                if *module == project.entry && reader == "stamp_total" => Some(("read", init)),
            _ => None,
        }
    }).collect::<Vec<_>>();
    let [("grow", grow), ("write", _), ("read", _)] = authority_sites.as_slice() else {
        panic!("expected growth and then the two exact scoped windows")
    };
    assert!(project.is_checked_byte_grow(project.entry, grow));
    let detached = (**grow).clone();
    assert!(!project.is_checked_byte_grow(project.entry, &detached));
    let diagnostics = ownership::check(&project);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}
