use wang_core::{driver::build_sources, BufferHost, Vm};

const PREFIX: &str = r#"
class Config { value: int32; }
var unknown: bool = false;
fn unready() -> bool { return later.value > 0; }
"#;
const END: &str = "let later: Config = new Config { value: 99 };";

#[test]
fn checked_boolean_paths_keep_only_possible_required_global_edges() {
    let code = format!(r#"{PREFIX}
let skipped = ((511 as uint8) == (0 as uint8)) && unready();
let chosen: Config = match ((!true) == false) {{
    true if ((0 as int32) as bool) => later,
    true => new Config {{ value: 42 }},
    _ => later,
}};
let branch = compute();
{END}
fn compute() -> int32 {{
    while ((0 as int32) > (1 as int32)) {{ return later.value; }}
    if (((-1) as uint64) > (0 as uint64)) {{ return 7; }}
    return later.value;
}}
fn main() {{ Io.Println(skipped); Io.Println(chosen.value); Io.Println(branch); }}
"#);
    let project = build_sources("main.wang", &[("main.wang".into(), code)]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "false\n42\n7\n");
}

#[test]
fn selected_reads_mutable_condition_and_required_left_operand_still_fail() {
    for (root, expression) in [
        ("let result", "((0 as uint8) == (0 as uint8)) && unready()"),
        ("let result", "unready() && ((0 as uint8) == (1 as uint8))"),
        ("let result", "unknown || unready()"),
        ("let result: Config",
         "match ((0 as int32) < (1 as int32)) { true => later, _ => new Config { value: 1 } }"),
    ] {
        // Admission-only negatives: these initializers are never executed.
        let text = format!("{PREFIX}\n{root} = {expression};\n{END}\nfn main() {{}}");
        let errors = build_sources("main.wang", &[("main.wang".into(), text)]).unwrap_err();
        assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_GLOBAL_INIT_ORDER")),
            "{expression}: {errors:?}");
    }

    let dead_type_error = format!("{PREFIX}\nlet result: Config = match ((0 as int32) < (1 as int32)) \
        {{ true => new Config {{ value: 1 }}, _ => false }};\n{END}\nfn main() {{}}");
    let errors = build_sources("main.wang", &[("main.wang".into(), dead_type_error)]).unwrap_err();
    assert!(errors.iter().any(|error| error.message.contains("type mismatch")), "{errors:?}");
}
