use wang_core::{
    ast::ExprKind,
    checker::Res,
    driver::build_sources,
    ir::{executable_body, Call, CallTarget, Code, Integer, Statement},
    types::UIntTy,
    BufferHost, Span, Type, Vm,
};

const SOURCE: &str = include_str!("../../../tests/b04-specialized-wide-literals.test.wang");
const U64: Type = Type::UInt(UIntTy::U64);

#[test]
fn checked_wide_operands_keep_their_bits_order_and_qualified_instance() {
    let project = build_sources(
        "main.wang",
        &[
            ("main.wang".into(), SOURCE.into()),
            (
                "fixtures/b04-generics/left.wang".into(),
                include_str!("../../../tests/fixtures/b04-generics/left.wang").into(),
            ),
            (
                "fixtures/b04-generics/right.wang".into(),
                include_str!("../../../tests/fixtures/b04-generics/right.wang").into(),
            ),
        ],
    )
    .unwrap();

    let key = format!("m{}::checked_wide_literals_keep_their_own_slot", project.entry);
    let body = executable_body(&project, &project.functions[&key])
        .unwrap()
        .unwrap();
    let inspect = |binding: &str, position: usize, magnitude: u64, tuple: &[Type]| {
        let init = body
            .instructions
            .iter()
            .find_map(|op| match &op.op {
                Statement::Bind { name, init } if name == binding => Some(init),
                _ => None,
            })
            .unwrap();
        let call = Call::lower(init, &project.resolutions[init.id as usize]).unwrap();
        assert!(call.requires_checked_direct_call());
        let CallTarget::Function {
            module,
            name,
            is_extern: false,
        } = call.target else {
            panic!("expected a checked direct specialization");
        };
        let f = &project.functions[&format!("m{module}::{name}")];
        let instance = f.generic_instance.as_ref().unwrap();
        assert_eq!(instance.concrete_types.as_slice(), tuple);
        assert_eq!(project.functions[&instance.template].module, module);
        assert_eq!(project.types[init.id as usize], f.ret);
        assert_eq!(call.operands().count(), f.params.len());
        let arg = call.operands().nth(position).unwrap();
        assert!(matches!(arg.kind, ExprKind::WideInt(bits) if bits == magnitude));
        assert_eq!(f.params[position].1, U64);
        assert_eq!(project.types[arg.id as usize], U64);
        let Res::Compute { op } = &project.resolutions[arg.id as usize] else {
            panic!("missing checked unsigned literal");
        };
        assert_eq!(op.integer, Some(Integer::Unsigned(UIntTy::U64)));
        assert_eq!(op.code, Code::Constant(magnitude as i64));
        (instance.template.clone(), f.key.clone())
    };
    let left = inspect("a", 1, u64::MAX, &[U64]);
    let right = inspect("b", 1, u64::MAX, &[U64]);
    assert_ne!(left.0, right.0);
    assert_ne!(left.1, right.1);
    assert_eq!(left, inspect("c", 2, u64::MAX, &[U64]));
    let pair = inspect("x", 1, 1 << 63, &[U64, Type::Bool]);
    assert_eq!(pair, inspect("y", 3, u64::MAX, &[U64, Type::Bool]));
    let flipped = inspect("z", 0, u64::MAX, &[Type::Bool, U64]);
    assert_eq!(pair.0, flipped.0);
    assert_ne!(pair.1, flipped.1);
    let instances = project
        .functions
        .values()
        .filter(|f| f.generic_instance.is_some())
        .count();
    assert_eq!(instances, 6);

    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "1234\n0\n9223372036854775809\n");
}

const DECL: &str = r#"
    fn pick<T>(a:T,b:T)->T { return a; }
    fn keep<T,U>(tag:U,a:T,b:T)->T { return a; }
    fn fixed<T>(tag:uint64,a:T)->T { return a; }
"#;

#[test]
fn a_wide_literal_cannot_borrow_any_other_width_or_result_context() {
    const HIGH: &str = "9223372036854775808";
    for statement in [
        "let n:uint64 = pick(HIGH, 1);",
        "let n:uint64 = pick(1, HIGH);",
        "let n:uint64 = keep(anchor, HIGH, 1);",
        "fixed(anchor, HIGH);",
        "let n:int64 = 1; pick(n, HIGH);",
        "let n:uint32 = 1; pick(HIGH, n);",
        "pick(anchor, anchor); pick(HIGH, 1);",
        "pick(anchor, pick(HIGH, 1));",
        "pick(anchor, HIGH + 1);",
    ] {
        let text = statement.replace("HIGH", HIGH);
        let source = format!("{DECL} fn main() {{ let anchor:uint64=1; {text} }}");
        let ds = build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
        let at = source.find(HIGH).unwrap();
        let expected = Span::new(at, at + HIGH.len());
        assert!(
            ds.iter().any(|d| {
                d.code.as_deref() == Some("E_INT_LITERAL_RANGE") && d.span == Some(expected)
            }),
            "{text}: {ds:?}"
        );
    }
}

#[test]
fn one_valid_anchor_never_converts_a_conflicting_concrete_argument() {
    let source = r#"
        fn choose<T>(a:T,b:T,c:T)->T { return b; }
        fn main() {
            let wide:uint64=0;
            let other:int64=1;
            choose(18446744073709551615, wide, other);
        }
    "#;
    let ds = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
    let at = source.rfind("other").unwrap();
    assert!(
        ds.iter().any(|d| {
            d.code.as_deref() == Some("E_GENERIC_INFERENCE")
                && d.span == Some(Span::new(at, at + "other".len()))
        }),
        "{ds:?}"
    );
}
