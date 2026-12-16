use wang_core::{driver::build_sources, BufferHost, Vm};

const VALID: &str = r#"
class Config { value: int32; }

let chosen: Config = match (1) {
    0 if (later.value > 0) => later,
    1 if (false) => later,
    1 if (probe()) => new Config { value: 13 },
    1 => new Config { value: 42 },
    _ => later,
};
let signed: Config = match (-7) {
    -7 => new Config { value: 17 },
    _ => later,
};
let wrapped: Config = match (511 as uint8) {
    255 => new Config { value: 23 },
    _ => later,
};
let wide: Config = match ((-1) as uint64) {
    18446744073709551615 => new Config { value: 29 },
    _ => later,
};
let later: Config = new Config { value: 99 };

fn probe() -> bool {
    Io.Println("selected guard");
    return false;
}
fn main() {
    Io.Println(chosen.value);
    Io.Println(signed.value);
    Io.Println(wrapped.value);
    Io.Println(wide.value);
}
"#;

#[test]
fn integer_match_cold_dependencies_follow_only_proved_checked_paths() {
    let build = build_sources("main.wang", &[("main.wang".into(), VALID.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(build, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "selected guard\n42\n17\n23\n29\n");

    for expr in [
        "match (1) { 1 => later, _ => new Config { value: 0 } }",
        "match (1) { 1 if (later.value > 0) => new Config { value: 0 }, _ => new Config { value: 1 } }",
        "match (1) { 1 if (choice) => new Config { value: 0 }, _ => later }",
        "match (number) { 1 => new Config { value: 0 }, _ => later }",
    ] {
        let source = format!(
            "class Config {{ value: int32; }} var choice: bool = false; var number: int32 = 1;              let selected: Config = {expr}; let later: Config = new Config {{ value: 99 }}; fn main() {{}}"
        );
        let outcome = build_sources("main.wang", &[("main.wang".into(), source.clone())]);
        let Err(diagnostics) = outcome else { panic!("accepted an unready read: {expr}") };
        let [diagnostic] = diagnostics.as_slice() else { panic!("{expr}: {diagnostics:?}") };
        assert_eq!(diagnostic.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"), "{expr}: {diagnostics:?}");
        let span = diagnostic.span.unwrap();
        assert_eq!(&source[span.start as usize..span.end as usize], "later");
        assert_eq!(span.start as usize, source.find("later").unwrap());
    }

    let invalid_dead_arm = r#"
        class Config { value: int32; }
        let chosen: Config = match (1) { 1 => new Config { value: 42 }, _ => false };
        fn main() {}
    "#;
    let outcome = build_sources("main.wang", &[("main.wang".into(), invalid_dead_arm.into())]);
    let Err(diagnostics) = outcome else { panic!("a dead arm still requires the checked type") };
    assert!(diagnostics.iter().any(|d| d.message.contains("type mismatch")), "{diagnostics:?}");
}
