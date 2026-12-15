use std::sync::{Arc, Mutex, Weak};
use wang_core::{
    driver::build_sources,
    ir::{executable_body, owned_transfer, OwnedInput, Statement},
    value::Shared,
    BufferHost, CheckedProject, Diagnostic, Host, Span, Value, Vm,
};

const PROGRAM: &str = include_str!("../../../tests/owned-arc-pair.test.wang");
const PAIR: &str = "struct pair { left: Arc<int64>; right: Arc<int64>; }";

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
fn owner_intervals_are_not_plain_data_and_preserve_the_tagged_layout() {
    let p = check(&format!("{PAIR}
        struct raw {{ left: uint64; right: uint64; }}
        struct ticket {{ serial: uint32; payload: Arc<int64>; }}
        fn main() {{}}")).unwrap();
    let owners = p.value_layout("m0::pair").unwrap();
    let data = p.value_layout("m0::raw").unwrap();
    assert_eq!((owners.size, owners.align), (16, 8));
    assert_eq!((owners.size, owners.align), (data.size, data.align));
    assert_eq!(owners.fields.iter().map(|f| (f.offset, f.size, f.align)).collect::<Vec<_>>(),
        [(0, 8, 8), (8, 8, 8)]);
    assert!(owners.fields.iter().all(|f| f.type_id == "arc<int64>"));
    assert!(!owners.is_pod() && data.is_pod());
    assert_ne!(owners.fingerprint(), data.fingerprint());
    let tagged = p.value_layout("m0::ticket").unwrap();
    assert!(!tagged.is_pod());
    assert_eq!(tagged.fingerprint(),
        "sha256:48c04cdc073aeec636b8976ee9d2b3a46f146443e59d0036ccede1a69cc232d9");
}

#[test]
fn member_order_and_retains_are_proved_independently_of_expression_order() {
    let p = check(&format!("{PAIR}
        fn main() {{
            let initial = Arc.New(4000000000);
            var live = new pair {{ right: initial, left: Arc.New(5000000000) }};
            let saved = live;
            live = new pair {{ right: initial, left: initial }};
            live = saved;
        }}")).unwrap();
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
    assert!(make.owns_first());
    let OwnedInput::Pair { owners, retained } = make.input else { panic!() };
    assert!(owners[0].span.start > owners[1].span.start);
    assert_eq!(retained, [None, Some(init(0).id)]);
    let copy = owned_transfer(&p, init(2), None).unwrap().unwrap();
    assert!(copy.owns_first());
    assert!(matches!(copy.input, OwnedInput::Copy { source } if source == init(1).id));
    let update = owned_transfer(&p, &store(3).rhs, Some(store(3))).unwrap().unwrap();
    assert_eq!(update.destination, init(1).id);
    let OwnedInput::Pair { owners, retained } = update.input else { panic!() };
    assert_ne!(owners[0].id, owners[1].id);
    assert_eq!(retained, [Some(init(0).id); 2]);
    assert!(owned_transfer(&p, &store(3).rhs, Some(store(4))).is_err());
    assert!(owned_transfer(&p, &store(4).rhs, None).is_err());
}

#[test]
fn distinct_and_identical_members_copy_overwrite_and_retire_on_all_local_exits() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(check(PROGRAM).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "1234\npaired owners passed\n");
}

#[derive(Default)]
struct Witness(Vec<Weak<Mutex<Shared>>>);

impl Host for Witness {
    fn print(&mut self, _: &str) {}
    fn eprint(&mut self, _: &str) {}
    fn now_ms(&mut self) -> i64 { 0 }
    fn call_extern(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        assert_eq!(name, "observe");
        assert!(self.0.is_empty(), "the second initializer ran twice");
        let [Value::WeakArc(a), Value::WeakArc(b), Value::WeakArc(prefix)] = args else {
            panic!("expected weak observers only")
        };
        assert!(!a.ptr_eq(b) && !a.ptr_eq(prefix) && !b.ptr_eq(prefix));
        // The destination is still intact; only the first replacement member
        // and its independent lexical source own the third allocation.
        assert_eq!([a.strong_count(), b.strong_count(), prefix.strong_count()], [1, 1, 2]);
        self.0.extend([a.clone(), b.clone(), prefix.clone()]);
        Err("second initializer stopped".into())
    }
}

#[test]
fn a_recoverable_second_operand_error_retires_the_prefix_and_original_pair() {
    let p = check(&format!(r#"{PAIR}
        extern fn observe(a: Weak<int64>, b: Weak<int64>, c: Weak<int64>) -> int64;
        fn main() {{
            let seed = Arc.New(4000000000);
            let prefix = seed.Downgrade();
            var x = new pair {{ left: Arc.New(5000000000), right: Arc.New(6000000000) }};
            let a = x.left.Downgrade();
            let b = x.right.Downgrade();
            x = new pair {{ right: Arc.New(observe(a, b, prefix)), left: seed }};
            Assert(false);
        }}"#)).unwrap();
    let mut vm = Vm::new(Witness::default());
    vm.load(p, false).unwrap();
    let errors = vm.run().unwrap_err();
    assert!(errors.iter().any(|d| d.message.contains("second initializer stopped")), "{errors:?}");
    let observed = &vm.host().0;
    assert_eq!(observed.len(), 3);
    assert!(observed.iter().all(|weak| weak.upgrade().is_none()));
}

#[test]
fn unsupported_owner_shapes_and_escapes_stay_rejected() {
    reject(include_str!("../../../tests/fixtures/owned-arc-pair/extract.wang.txt"),
        "E_OWNED_RECORD", Some("value.left"));
    for declaration in [
        "pub struct pair { left: Arc<int64>; right: Arc<int64>; }",
        "struct Export { left: Arc<int64>; right: Arc<int64>; }",
        "struct bad { left: Arc<int64>; right: Arc<uint64>; }",
        "struct bad { left: Rc<int64>; right: Arc<int64>; }",
        "struct bad { a: Arc<int64>; b: Arc<int64>; c: Arc<int64>; }",
    ] {
        reject(&format!("{declaration} fn main() {{}}"), "E_VALUE_LAYOUT", None);
    }
    for field in ["pair", "[pair; 1]"] {
        reject(&format!("{PAIR} struct nested {{ p: {field}; }} fn main() {{}}"),
            "E_VALUE_LAYOUT", None);
    }
    let init = "let x = new pair { left: Arc.New(4000000000), right: Arc.New(5000000000) };";
    reject(&format!("{PAIR} fn main() {{ {init} return; let escaped = x.right; }}"),
        "E_OWNED_RECORD", Some("x.right"));
    reject(&format!("{PAIR} fn work() {{ {init} }} fn main() {{ let t = Task.Launch(work); }}"),
        "E_OWNED_RECORD", None);
    reject(&format!("{PAIR} fn main() {{
        var seed = Arc.New(4000000000);
        seed = Arc.New(5000000000);
        let x = new pair {{ left: seed, right: Arc.New(6000000000) }};
    }}"), "E_OWNED_RECORD", Some("seed"));
}
