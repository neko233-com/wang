//! Definite values are a checker boundary: never run the rejected sources.
use std::sync::Arc;
use wang_core::{
    driver::{build_script, build_sources},
    manifest::{Manifest, Project},
    parser::{ScriptEntry, ScriptInput},
    BufferHost, CheckedProject, Diagnostic, Vm,
};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn rejects_at(source: &str, token: &str) {
    let issues = check(source).expect_err(source);
    let start = source.rfind(token).unwrap();
    assert_eq!(issues.len(), 1, "{source}: {issues:?}");
    assert_eq!(issues[0].code.as_deref(), Some("E_VOID_VALUE"), "{source}");
    let span = issues[0].span.expect("original producer or type span");
    assert_eq!(span.start as usize, start, "{source}");
    assert_eq!(span.end as usize, start + token.len(), "{source}");
}

#[test]
fn unused_declarations_also_need_a_real_element_type() {
    for declaration in [
        "class Packet { field: [void]; }",
        "class Packet { field: Map<string, void>; }",
        "class Packet { field: List<[void]>; }",
        "fn inspect(data: ReadOnlyMap<void, int32>) {}",
        "fn inspect(data: Channel<void>) {}",
        "fn inspect(data: rc<void>) {}",
        "fn missing() -> [void] { return [12]; }",
        "interface Sink { fn put(value: void); }",
    ] {
        rejects_at(&format!("// 资料\n{declaration}"), "void");
    }
    check("fn consume<T>(x: T) {} fn f() { consume(0); }").unwrap();
    check("interface Sink { fn put(value: int32); } class Packet { field: List<[bool]>; }")
        .unwrap();
}

#[test]
fn typed_any_and_array_inference_do_not_hide_void_calls() {
    for declaration in [
        "let global: any = touch();",
        "fn f() { let item: any = touch(); }",
        "fn f() { var item: any = 0; item = touch(); }",
        "fn f() { let item = touch() as any; }",
        "fn f() { let items = [touch()]; }",
        "fn f() { let items = [1, touch()]; }",
        "fn f() { let items = [[touch()]]; }",
        "fn f() { let items: List<any> = [touch()]; }",
        "fn f() { let items: List<any> = []; items.Push(touch()); }",
        "fn f() { let items: Map<string, any> = Map.New(); items.Set(\"x\", touch()); }",
        "fn f() { take_any(touch()); }",
        "fn consume<T>(x: T) {} fn f() { consume(touch()); }",
        "fn f() -> any { return touch(); }",
        "fn main(args: [string]) -> any { return touch(); }",
        "fn f(hit: bool) -> any { if (hit) { return 1; } else { return touch(); } }",
        "fn f(hit: bool) -> any { while (hit) { return touch(); } return 0; }",
        "fn f() { let p = new Packet { id: 1, note: touch() }; }",
        "fn f(hit: bool) { let x: any = match (hit) { true => 1, false => touch() }; }",
    ] {
        let source = format!(
            "// 物品\nfn touch() {{}} fn take_any(x: any) {{}} \
             class Packet {{ id: int32; note: any; }}\n{declaration}"
        );
        rejects_at(&source, "touch()");
    }
}

#[test]
fn implicit_storage_consumers_validate_the_producer_not_the_wrapper() {
    for statement in [
        "let a = Rc.New(touch());",
        "let b = Arc.New(touch());",
        "let frame = Arena.Begin(); frame.Alloc(touch()); frame.End();",
        "let object = Json.Order.New(); Json.Order.Set(object, \"id\", touch());",
    ] {
        rejects_at(&format!("fn touch() {{}} fn f() {{ {statement} }}"), "touch()");
    }
    rejects_at(
        "fn consume(n: int32) {} fn f() { let items = [1, 2]; let bad = items.Map(consume); }",
        "consume",
    );
}

#[test]
fn incomplete_returns_or_constructors_and_missing_option_arms_stay_errors() {
    for body in [
        "if (flag) { return Option.Some(0); }",
        "while (flag) { return Option.Some(0); }",
        "for i in 0..0 { return Option.None(); }",
    ] {
        let source = format!("fn read(flag: bool) -> Option<int64> {{ {body} }}");
        let issues = check(&source).unwrap_err();
        assert!(issues.iter().any(|d| d.span.is_some()
            && d.message.contains("may reach the end without returning")), "{issues:?}");
    }
    let source = "class Packet { id: int32; count: int32; } \
        fn make(hit: bool) -> Packet { if (hit) { return new Packet { id: 1, count: 2 }; } \
        return new Packet { id: 3 }; }";
    let issues = check(source).unwrap_err();
    assert!(issues.iter().any(|d| d.span.is_some() && d.message.contains("missing field `count`")));
    for (source, code) in [
        ("fn f(a: Option<int64>) -> int64 { return match (a) { Option.Some(x) => x }; }", "E_MATCH_MISSING"),
        ("fn f() -> any { return Option.None(); }", "E_OPTION_CONTEXT"),
        ("fn touch() {} fn f() { let x = Option.Some(touch()); }", "E_OPTION_PAYLOAD"),
        ("fn f() -> Option<string> { return Option.None(); }", "E_OPTION_PAYLOAD"),
    ] {
        let issues = check(source).unwrap_err();
        assert!(issues.iter().any(|d| d.code.as_deref() == Some(code)), "{source}: {issues:?}");
    }
}

#[test]
fn only_the_synthesized_script_echo_can_consume_a_void_return() {
    let root = std::env::current_dir().unwrap();
    let path = "slot-controls.script.wang";
    let project = Project {
        entry: root.join(path),
        root,
        manifest: Manifest::synthetic("slot-controls", path),
        single_file: true,
    };
    let script = |source: &str| build_script(&project, None, source.into(), ScriptInput::None);
    let (build, mode) = script("Io.Println(\"hello\") // no implicit value").unwrap();
    assert_eq!(mode, ScriptEntry::Echo);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(build.program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "hello\n");
    for source in [
        "fn main(args: [string]) -> any { return Io.Println(1); }",
        "fn hidden() -> any { return Io.Println(1); }\nIo.Println(2)",
        "let x: any = Io.Println(1)\nIo.Println(2)",
    ] {
        let issues = script(source).err().expect("only the exact implicit tail is exempt");
        let issue = issues.iter().find(|d| d.code.as_deref() == Some("E_VOID_VALUE"))
            .unwrap_or_else(|| panic!("{source}: {issues:?}"));
        let span = issue.span.unwrap();
        assert_eq!(&source[span.start as usize..span.end as usize], "Io.Println(1)");
    }
}

#[test]
fn real_dynamic_scalar_and_container_values_round_trip_in_the_vm() {
    let program = check(r#"
fn identity(data: any) -> any { return data; }
fn main() {
    let scalar: any = identity(41);
    let items = [2, 7];
    let sequence: any = identity(items);
    let recovered = sequence as [int32];
    Io.Println((scalar as int32) + recovered[1]);
}
"#).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "48\n");
}

#[test]
fn initialized_slots_and_explicit_absence_run_in_the_source_vm() {
    let project = check(include_str!("../../../tests/f2-void-value-slots.test.wang")).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "value slots passed\n");
}
