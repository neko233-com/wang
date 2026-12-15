use std::sync::{Arc, Mutex, Weak};
use wang_core::{
    driver::build_sources,
    ir::{executable_body, owned_transfer, OwnedInput, Statement},
    value::Shared,
    BufferHost, CheckedProject, Diagnostic, Host, Span, Value, Vm,
};

const PROGRAM: &str = include_str!("../../../tests/owned-local-arc-records.test.wang");

fn check(src: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), src.into())])
}

fn reject(src: &str, code: &str, token: Option<&str>) {
    let diagnostics = check(src).unwrap_err();
    let expected = token.map(|s| {
        let start = src.rfind(s).unwrap();
        Span::new(start, start + s.len())
    });
    assert!(diagnostics.iter().any(|d| d.code.as_deref() == Some(code)
        && d.span.is_some() && (expected.is_none() || d.span == expected)),
        "{src}: expected {code} at {expected:?}, got {diagnostics:?}");
}

#[test]
fn equal_width_does_not_make_an_owner_plain_data() {
    let program = check(
        "struct recA { id: uint32; owner: Arc<int64>; }
         struct B { id: uint32; owner: uint64; }
         struct C { data: B; } fn main() {}",
    ).unwrap();
    let a = program.value_layout("m0::recA").unwrap();
    let b = program.value_layout("m0::B").unwrap();
    assert_eq!((a.size, a.align), (16, 8));
    assert_eq!((a.size, a.align), (b.size, b.align));
    assert_eq!(a.fields.iter().map(|f| (f.offset, f.size, f.align)).collect::<Vec<_>>(),
        [(0, 4, 4), (8, 8, 8)]);
    assert_eq!(a.fields[1].type_id, "arc<int64>");
    assert_ne!(a.fingerprint(), b.fingerprint());
    assert!(!a.is_pod());
    assert!(b.is_pod() && program.value_layout("m0::C").unwrap().is_pod());
}

#[test]
fn checked_transfer_distinguishes_fresh_copy_retained_and_replacement() {
    let p = check(
        "struct row { code: uint32; link: Arc<int64>; }
         fn main() {
             let a = Arc.New(4000000000);
             var r = new row { link: Arc.New(5000000000), code: 7 };
             let s = r;
             r = new row { code: 8, link: a };
             r = s;
         }",
    ).unwrap();
    let body = executable_body(&p, &p.functions["m0::main"]).unwrap().unwrap();
    let init = |n: usize| {
        let Statement::Bind { init, .. } = &body.instructions[n].op else { panic!() };
        init
    };
    let store = |n: usize| {
        let Statement::Assign(s) = &body.instructions[n].op else { panic!() };
        s
    };
    let make = owned_transfer(&p, init(1), None).unwrap().unwrap();
    assert_eq!(make.destination, init(1).id);
    let OwnedInput::New { tag, owner, retained: None } = make.input else { panic!() };
    assert!(owner.span.start < tag.span.start); // spelled in reverse
    let copy = owned_transfer(&p, init(2), None).unwrap().unwrap();
    assert!(matches!(copy.input, OwnedInput::Copy { source } if source == init(1).id));
    let update = owned_transfer(&p, &store(3).rhs, Some(store(3))).unwrap().unwrap();
    assert_eq!(update.destination, init(1).id);
    assert!(matches!(update.input, OwnedInput::New { retained: Some(id), .. } if id == init(0).id));
    let overwrite = owned_transfer(&p, &store(4).rhs, Some(store(4))).unwrap().unwrap();
    assert!(matches!(overwrite.input, OwnedInput::Copy { source } if source == init(2).id));
    assert!(owned_transfer(&p, &store(3).rhs, Some(store(4))).is_err());
    assert!(owned_transfer(&p, &store(4).rhs, None).is_err());
}

#[test]
fn branch_overwrite_self_copy_and_lexical_exits_release_current_members() {
    let p = check(PROGRAM).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(p, false).unwrap();
    for name in [false, true] {
        let result = vm.run_function(0, "release", vec![Value::Bool(name)]).unwrap();
        assert!(matches!(result, Value::WeakArc(w) if w.upgrade().is_none()));
    }
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "owned record passed\n");
}

#[derive(Default)]
struct Witness(Vec<Weak<Mutex<Shared>>>);
impl Host for Witness {
    fn print(&mut self, _: &str) {}
    fn eprint(&mut self, _: &str) {}
    fn now_ms(&mut self) -> i64 { 0 }
    fn call_extern(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        assert_eq!(name, "observe");
        let [Value::WeakArc(w)] = args else { panic!("expected a weak observer") };
        assert_eq!(w.strong_count(), 1);
        self.0.push(w.clone());
        Ok(Value::Void)
    }
}

#[test]
fn failure_before_replacement_releases_both_live_instances_without_publication() {
    // This callback only retains weak observers. It is not an embed DTO or a
    // native import. No owning record is passed out of its lexical scope.
    let p = check(
        r#"struct pair { key: uint32; link: Arc<int64>; }
        extern fn observe(w: Weak<int64>);
        fn fail() -> uint32 { Assert(false); return 3; }
        fn main() {
            var x = new pair { key: 1, link: Arc.New(4000000000) };
            let saved = x;
            x = new pair { key: 2, link: Arc.New(5000000000) };
            let a = saved.link.Downgrade();
            let b = x.link.Downgrade();
            observe(a);
            observe(b);
            x = new pair { link: Arc.New(6000000000), key: fail() };
            observe(b);
        }"#,
    ).unwrap();
    let mut vm = Vm::new(Witness::default());
    vm.load(p, false).unwrap();
    let errors = vm.run().unwrap_err();
    assert!(errors.iter().any(|e| e.message.to_lowercase().contains("assert")), "{errors:?}");
    let seen = &vm.host().0;
    assert_eq!(seen.len(), 2);
    assert!(!seen[0].ptr_eq(&seen[1]));
    assert!(seen.iter().all(|w| w.upgrade().is_none()));
}

#[test]
fn unsupported_owned_placements_and_unsigned_lookalikes_are_refused() {
    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!("../../../tests/fixtures/owned-local-arc-records/", $name, ".wang.txt"))
        };
    }
    reject(fixture!("extract"), "E_OWNED_RECORD", Some("x.owner"));
    reject(fixture!("unproved"), "E_OWNED_RECORD", Some("build()"));
    reject(fixture!("pass"), "E_OWNED_RECORD", None);
    reject(fixture!("nested"), "E_VALUE_LAYOUT", None);
    // A leading uppercase letter is also an export in Wang.
    for head in ["pub struct exposed", "struct Exposed"] {
        reject(&format!("{head} {{ id: uint32; link: Arc<int64>; }} fn main() {{}}"),
            "E_VALUE_LAYOUT", None);
    }
    reject(fixture!("rows"), "E_PACKED_LOCAL_LAYOUT", None);
    for fields in [
        "id: uint64; a: Arc<int64>;",
        "a: Arc<int64>; id: uint32;",
        "id: uint32; a: Arc<int64>; b: Arc<int64>;",
        "id: uint32; a: Rc<int64>;",
        "id: uint32; a: Arc<uint64>;",
    ] {
        reject(&format!("struct recA {{ {fields} }} fn main() {{}}"), "E_VALUE_LAYOUT", None);
    }
}

#[test]
fn dead_escapes_unknown_observers_and_worker_routes_are_not_authorized() {
    let decl = "struct packet { n: uint32; v: Arc<int64>; }";
    let init = "let p = new packet { n: 1, v: Arc.New(4000000000) };";
    for tail in [
        "return; let out = p.v;",
        "let other = p.v.Clone();",
        "let number = p.v.StrongCount();",
        "let temp = (new packet { n: 2, v: Arc.New(5000000000) }).v.Get();",
    ] {
        reject(&format!("{decl} fn main() {{ {init} {tail} }}"), "E_OWNED_RECORD", None);
    }
    reject(&format!("{decl} fn holder() {{ {init} }} fn worker() {{ holder(); }}
        fn main() {{ let task = Task.Launch(worker); Assert(task.Join()); }}"),
        "E_OWNED_RECORD", None);
    reject(&format!("{decl} fn main() {{
        var x = Arc.New(4000000000);
        x = Arc.New(5000000000);
        let p = new packet {{ n: 1, v: x }};
    }}"), "E_OWNED_RECORD", Some("x"));
}
