use std::sync::Arc;
use wang_core::driver::build_sources;
use wang_core::{BufferHost, CheckedProject, Diagnostic, Host, Vm};

const DECL: &str = "class C { v: int32; } fn consume(take x: C) -> int32 { return x.v; }";

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn rejects(code: &str, text: &str) {
    let source = format!("{DECL} {text}");
    let diags = check(&source).expect_err(text);
    assert!(
        diags.iter().any(|d| d.code.as_deref() == Some(code)),
        "{text}: {diags:?}"
    );
}

#[test]
fn mandatory_checks_uses_across_ordered_operands_and_control_edges() {
    rejects(
        "E_MOVE_USE",
        "fn f() { let x = new C {v:1}; consume(x); Io.Println(x.v); }",
    );
    rejects(
        "E_MOVE_USE",
        "fn both(take x:C, after:int32) {} fn f() { let x = new C {v:1}; both(x,x.v); }",
    );
    rejects(
        "E_MOVE_USE",
        "fn both(take x:C, take y:C) {} fn f() { let x = new C {v:1}; both(x,x); }",
    );
    rejects(
        "E_MOVE_USE",
        "fn f(flag:bool) { let x = new C {v:1}; if (flag) { consume(x); } Io.Println(x.v); }",
    );
    rejects(
        "E_MOVE_USE",
        "fn f(flag:bool) { let x = new C {v:1}; while (flag) { consume(x); } }",
    );
    rejects("E_MOVE_USE", "fn f(flag:bool) { let x = new C {v:1}; let z = flag && consume(x) == 1; Io.Println(x.v); }");
    rejects("E_MOVE_USE", "fn f(flag:bool) { let x = new C {v:1}; let z = match (flag) { true => consume(x), false => x.v }; Io.Println(x.v); }");
}

#[test]
fn reference_exposure_and_unproved_ownership_are_not_transferable() {
    rejects("E_TAKE_OWNER", "fn f(x:C) { consume(x); }");
    rejects(
        "E_TAKE_OWNER",
        "fn f() { let x = new C {v:1}; let alias = x; consume(x); }",
    );
    rejects(
        "E_TAKE_OWNER",
        "fn f() { let x = new C {v:1}; let alias = x; consume(alias); }",
    );
    rejects("E_TAKE_OWNER", "fn read(x:C) -> int32 { return x.v; } fn f() { let x = new C {v:1}; read(x); consume(x); }");
    rejects(
        "E_TAKE_OWNER",
        "var global = new C {v:1}; fn f() { consume(global); }",
    );
    rejects(
        "E_TAKE_OWNER",
        "fn make() -> C { return new C {v:1}; } fn f() { consume(make()); }",
    );
    rejects(
        "E_TAKE_SIGNATURE",
        "class Nested { inner:C; } fn n(take r:Nested) {}",
    );
    rejects(
        "E_TAKE_SIGNATURE",
        "struct Record { v:int32; } fn n(take r:Record) {}",
    );
    rejects("E_TAKE_SIGNATURE", "fn n(take r:int32) {}");
}

#[test]
fn unchecked_dispatch_paths_are_rejected() {
    rejects("E_TAKE_TARGET", "fn f() { let handle = consume; }");
    rejects(
        "E_TAKE_TARGET",
        "fn f() { Task.Launch(consume, new C {v:1}); }",
    );
    rejects(
        "E_TAKE_TARGET",
        "fn f() { Task.LaunchWith(Cancel.Token(), consume, new C {v:1}); }",
    );
    rejects(
        "E_TAKE_TARGET",
        "fn f() { Task.LaunchScoped(consume, new C {v:1}); }",
    );
    rejects(
        "E_TAKE_TARGET",
        "fn f() { Task.Launch(consume(new C {v:1})); }",
    );
    rejects(
        "E_TAKE_TARGET",
        "fn f() { Task.LaunchWith(Cancel.Token(), consume(new C {v:1})); }",
    );
    rejects(
        "E_TAKE_TARGET",
        "fn f() { let xs = [new C {v:1}]; xs.Map(consume); }",
    );
    rejects("E_TAKE_TARGET", "var n = consume(new C {v:1});");
    rejects("E_TAKE_SIGNATURE", "extern fn n(take x:C);");
    rejects("E_TAKE_SIGNATURE", "fn n<T>(take x:C) {}");
    rejects("E_TAKE_SIGNATURE", "class Owner { fn method(take x:C) {} }");
    rejects("E_TAKE_SIGNATURE", "interface I { fn method(take x:C); }");
    rejects(
        "E_TAKE_SIGNATURE",
        "@extension pub fn extension(take x:C) {}",
    );
    let errors = check(&format!(
        "{DECL} fn f() {{ wang func consume(new C {{v:1}}); }}"
    ))
    .expect_err("spawn must reject transfer");
    assert!(
        errors.iter().any(|d| d
            .message
            .contains("spawn cannot call a function with take parameters")),
        "{errors:?}"
    );
}

#[test]
fn import_is_checked_and_host_cannot_bypass_transfer() {
    let project = build_sources("main.wang", &[
        ("main.wang".into(), r#"import "side.wang" as s; fn main() {
            let cell = new s.Cell { v: 21 }; Io.Println(s.Double(cell));
        }"#.into()),
        ("side.wang".into(), "pub class Cell { v:int32; } pub fn Double(take x:Cell) -> int32 { return x.v * 2; }".into()),
    ]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "42\n");
    let errors = vm.run_function(1, "Double", Vec::new()).unwrap_err();
    assert!(errors[0]
        .message
        .contains("host or indirect calls cannot invoke a function with take parameters"));
}

#[test]
fn contextual_modifier_does_not_reserve_the_identifier() {
    let project = check(
        "fn value(take:int32) -> int32 { return take; } fn main() { AssertEq(value(42),42); }",
    )
    .unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}

#[test]
fn vm_releases_the_taken_local_without_waiting_for_the_caller_scope() {
    struct HeapProbe;
    impl Host for HeapProbe {
        fn print(&mut self, _: &str) {}
        fn eprint(&mut self, _: &str) {}
        fn now_ms(&mut self) -> i64 {
            wang_core::value::heap_live_count() as i64
        }
    }

    let program = check(
        r#"
        class C { v:int32; }
        fn consume(take x:C) -> int64 {
            AssertEq(x.v, 7);
            return Time.NowMs();
        }
        fn main() {
            let before = Time.NowMs();
            let x = new C {v:7};
            AssertEq(Time.NowMs(), before + 1);
            AssertEq(consume(x), before + 1);
            AssertEq(Time.NowMs(), before);
        }
    "#,
    )
    .unwrap();
    let mut vm = Vm::new(HeapProbe);
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}
