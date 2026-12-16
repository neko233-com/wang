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
fn snapshot_result_does_not_gain_read_window_or_growth_authority() {
    for (helper, use_copy, code) in [
        ("", "let ok = Bytes.TryGrow(saved,5);", "E_BYTES_GROW_OWNER"),
        (
            "fn read(w:memview)->int32 { return w[0]; }",
            "Bytes.WithReadWindow(saved,0,1,read);",
            "E_READ_WINDOW_OWNER",
        ),
    ] {
        let src = format!(
            "{helper} fn f() {{ let owner = Bytes.New(3);
                let saved = owner.Slice(0,1); {use_copy} }}"
        );
        reject(&src, code, &["saved"]);
    }
}

#[test]
fn slice_fixture_reaches_both_checked_windows_and_mutates_only_the_detached_copy() {
    let project = check(include_str!("../../../tests/fixtures/detached-slice-write-window.wang")).unwrap();
    assert!(ownership::check(&project).is_empty());
    let main = &project.functions[&format!("m{}::main", project.entry)];
    let body = executable_body(&project, main).unwrap().unwrap();
    let mut copies = Vec::new();
    for instruction in &body.instructions {
        let Statement::Bind { name, init } = &instruction.op else { continue };
        if matches!(&project.resolutions[init.id as usize], Res::Method { name } if name == "Slice") {
            copies.push(name.as_str());
            assert_eq!(project.types[init.id as usize], wang_core::Type::Bytes);
        }
    }
    assert_eq!(copies, ["saved", "empty"]);
    assert_eq!(project.resolutions.iter().filter(|res| {
        matches!(res, Res::WriteWindow { module, writer } if *module == project.entry && writer == "edit")
    }).count(), 2);

    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "12\n91\n1234\n91\n66\n66\n0\n0\n");
}

#[test]
fn detached_slice_write_window_requires_a_direct_unexposed_concrete_binding() {
    const EDIT: &str = "fn edit(var w:memview)->int32 { return w.Len(); }";
    for (init, after) in [
        ("let saved = Slice(owner,0,1);", ""),
        ("var saved = owner; saved = owner.Slice(0,1);", ""),
        ("var saved = owner.Slice(0,1); saved = owner;", ""),
        ("let saved = owner.Slice(0,1);", "let alias = saved;"),
        ("let saved = owner.Slice(0,1);", "let boxed: any = saved;"),
        ("let saved = owner.Slice(0,1);", "let alias = saved.View().Sub(0,1);"),
        ("let saved = owner.Slice(0,1);", "if (flag) { let alias = saved; }"),
        ("let saved = owner.Slice(0,1);", "while (flag) { let alias = saved; break; }"),
    ] {
        let source = format!(
            "{EDIT} fn Slice(b:byte[], lo:int32, hi:int32)->byte[] {{ return b.Slice(lo,hi); }}
            fn f(flag:bool) {{ let owner=Bytes.New(3); {init} {after}
                Bytes.WithWriteWindow(saved,0,1,edit); }}"
        );
        reject(&source, "E_WRITE_WINDOW_OWNER", &["saved"]);
    }
    for init in [
        "let saved = owner.View().Sub(0,1);",
        "let saved: any = owner.Slice(0,1);",
    ] {
        let source = format!(
            "{EDIT} fn f() {{ let owner=Bytes.New(3); {init}
                Bytes.WithWriteWindow(saved,0,1,edit); }}"
        );
        reject(&source, "E_WRITE_WINDOW", &["saved"]);
    }
    let source = format!(
        "{EDIT} fn expose(b:byte[])->int64 {{ return 1; }}
         fn f() {{ let owner=Bytes.New(3); let saved=owner.Slice(0,1);
             Bytes.WithWriteWindow(saved,0,expose(saved),edit); }}"
    );
    let errors = check(&source).expect_err(&source);
    let at = source.find("saved,0,expose").unwrap();
    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_WRITE_WINDOW_OWNER")
        && d.span == Some(Span::new(at, at + "saved".len()))), "{errors:?}");

    let source = "fn f(socket:int64) { let owner=Bytes.New(3); let saved=owner.Slice(0,1);
        let count=Net.TcpSendWindow(socket,saved,0,1); }";
    reject(source, "E_TCP_SEND_WINDOW_OWNER", &["saved"]);
}

#[test]
fn invalid_slice_still_fails_before_the_scoped_writer() {
    let project = check(r#"
        fn edit(var w:memview)->int32 { return w.Get(0); }
        fn main() {
            let owner = b"A";
            let saved = owner.Slice(0,2);
            Io.Println(Bytes.WithWriteWindow(saved,0,1,edit));
        }
    "#).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    let errors = vm.run().unwrap_err();
    let [err] = errors.as_slice() else { panic!("expected one runtime diagnostic: {errors:?}") };
    assert_eq!(err.message, "runtime error: byte[] slice 0..2 out of bounds (length 1)");
    assert!(vm.host().take_out().is_empty());
}

#[test]
fn detached_slice_invalid_write_window_range_stops_before_the_writer() {
    const SOURCE: &str = include_str!("../../../tests/fixtures/detached-slice-invalid-write-window.wang");
    let admitted_loan = SOURCE.replace("bound(2, 2)", "bound(2, 1)");
    for (source, expect, site) in [
        (SOURCE, "read window range out of bounds", "Bytes.WithWriteWindow"),
        (admitted_loan.as_str(), "memview index 2147483647 out of bounds (view length 1)", "view.Get"),
    ] {
        let project = check(source).unwrap();
        let mut vm = Vm::new(BufferHost::new());
        vm.load(project, false).unwrap();
        let errors = vm.run().unwrap_err();
        let [failure] = errors.as_slice() else { panic!("expected one runtime diagnostic: {errors:?}") };
        assert_eq!(failure.message, format!("runtime error: {expect}"));
        assert_eq!(failure.span.expect("located runtime diagnostic").start as usize, source.find(site).unwrap());
        assert_eq!(vm.host().take_out(), "1\n2\n");
    }
}
