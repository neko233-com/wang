use std::sync::Arc;
use wang_core::{
    checker::Res,
    driver::build_sources,
    ir::{executable_body, Statement},
    ownership, BufferHost, CheckedProject, Diagnostic, Span, Vm,
};

fn check(src: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), src.into())])
}

// Refusals stop at mandatory checking. Neither backend sees these programs.
fn reject(src: &str, code: &str, names: &[&str]) {
    let diagnostics = check(src).expect_err(src);
    let mut actual: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.code.as_deref() == Some(code))
        .map(|d| d.span.unwrap())
        .collect();
    actual.sort_by_key(|span| span.start);
    let expected: Vec<_> = names
        .iter()
        .map(|name| {
            let at = src.rfind(*name).unwrap();
            Span::new(at, at + name.len())
        })
        .collect();
    assert_eq!(actual, expected, "{src}: {diagnostics:?}");
}

#[test]
fn snapshot_survives_two_grows_with_real_view_and_checked_windows() {
    let p = check(include_str!("../../../tests/byte-slice-owner.test.wang")).unwrap();
    assert!(ownership::check(&p).is_empty());
    let worker = &p.functions[&format!("m{}::exercise_slice", p.entry)];
    let body = executable_body(&p, worker).unwrap().unwrap();
    let mut slices = 0;
    let mut grows = 0;
    for instruction in &body.instructions {
        let Statement::Bind { init, .. } = &instruction.op else { continue };
        match &p.resolutions[init.id as usize] {
            Res::Method { name } if name == "Slice" => slices += 1,
            Res::Builtin { name } if name == "Bytes.TryGrow" => {
                assert!(p.is_checked_byte_grow(p.entry, init));
                assert!(!p.is_checked_byte_grow(p.entry, &(*init).clone()));
                grows += 1;
            }
            _ => {}
        }
    }
    assert_eq!((slices, grows), (2, 2));
    let mut vm = Vm::new(BufferHost::new());
    vm.load(p, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "4188\n12\n");
}

const EXPOSE: &str = "fn expose(b:byte[], pos:int32)->int32 { return pos; }";

#[test]
fn slice_bounds_are_checked_even_when_the_receiver_is_already_exposed() {
    for prior in ["", "let raw = owner.View();"] {
        let src = format!(
            "{EXPOSE} fn f() {{ let owner = Bytes.New(3); let second = Bytes.New(3); {prior}
                let saved = owner.Slice(expose(owner,0), expose(second,2));
                let a = Bytes.TryGrow(owner,5); let b = Bytes.TryGrow(second,5); }}"
        );
        reject(&src, "E_BYTES_GROW_OWNER", &["owner", "second"]);
    }
    // The first bound can be harmless and the second still publish the owner.
    let src = format!(
        "{EXPOSE} fn f() {{ let owner = Bytes.New(3);
            let saved = owner.Slice(0, expose(owner,2)); let ok = Bytes.TryGrow(owner,5); }}"
    );
    reject(&src, "E_BYTES_GROW_OWNER", &["owner"]);
}

#[test]
fn a_snapshot_never_restores_an_exposed_owner_at_joins_or_loop_backedges() {
    for statement in [
        "let raw = owner.View().Sub(0,1);",
        "let alias = owner;",
        "let erased:any = owner;",
        "if (flag) { let raw = owner.View(); }",
        "while (flag) { let alias = owner; break; }",
        "let result = Slice(owner,0,1);",
    ] {
        let src = format!(
            "fn Slice(b:byte[], lo:int32, hi:int32)->byte[] {{ return b.Slice(lo,hi); }}
             fn f(flag:bool) {{ let owner = Bytes.New(3); {statement}
                let saved = owner.Slice(0,1); let ok = Bytes.TryGrow(owner,5); }}"
        );
        reject(&src, "E_BYTES_GROW_OWNER", &["owner"]);
    }
    let src = "fn first(w:memview)->int32 { return w[0]; }
        fn f(flag:bool) { let owner = Bytes.New(3); while (flag) {
            let saved = owner.Slice(0,1);
            Bytes.WithReadWindow(owner,0,1,first);
            let alias = owner;
        } }";
    let errors = check(src).expect_err(src);
    let at = src.find("owner,0,1,first").unwrap();
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_READ_WINDOW_OWNER")
        && d.span == Some(Span::new(at, at + "owner".len()))), "{errors:?}");
}

#[test]
fn snapshot_result_has_no_new_owner_authority() {
    for (helper, use_copy, code) in [
        ("", "let ok = Bytes.TryGrow(saved,5);", "E_BYTES_GROW_OWNER"),
        (
            "fn read(w:memview)->int32 { return w[0]; }",
            "Bytes.WithReadWindow(saved,0,1,read);",
            "E_READ_WINDOW_OWNER",
        ),
        (
            "fn edit(var w:memview)->int32 { w[0] = 7; return w[0]; }",
            "Bytes.WithWriteWindow(saved,0,1,edit);",
            "E_WRITE_WINDOW_OWNER",
        ),
    ] {
        let src = format!(
            "{helper} fn f() {{ let owner = Bytes.New(3);
                let saved = owner.Slice(0,1); {use_copy} }}"
        );
        reject(&src, code, &["saved"]);
    }
}
