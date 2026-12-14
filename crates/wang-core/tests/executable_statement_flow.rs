use std::sync::Arc;

use wang_core::{
    driver::build_sources,
    flow,
    ir::{executable_body, Jump, Statement},
    BufferHost, CheckedProject, Diagnostic, Vm,
};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn execution_and_inspection_bind_distinct_nested_targets() {
    let p = checked(
        r#"
        fn main() {
            while (true) {
                for i in 0..3 {
                    if (i == 0) { continue; }
                    break;
                }
                if (false) { continue; }
                break;
            }
        }
        "#,
    )
    .unwrap();
    let f = &p.functions[&p.main_key().unwrap()];
    let body = executable_body(&p, f).unwrap().unwrap();
    // Cloning a checked definition must share the initialized code.
    assert!(std::ptr::eq(
        body,
        executable_body(&p, &f.clone()).unwrap().unwrap()
    ));
    let Statement::While {
        id: while_id,
        body: while_body,
        ..
    } = &body.instructions[0].op
    else {
        panic!("expected while");
    };
    let Statement::Range {
        id: range_id,
        body: range_body,
        ..
    } = &while_body.instructions[0].op
    else {
        panic!("expected range");
    };
    let Statement::Branch { if_true, .. } = &range_body.instructions[0].op else {
        panic!("expected range branch");
    };
    assert_ne!(while_id, range_id);
    assert!(matches!(
        &if_true.instructions[0].op,
        Statement::Jump(Jump::Continue(id)) if id == range_id
    ));
    assert!(matches!(
        &while_body.instructions[2].op,
        Statement::Jump(Jump::Break(id)) if id == while_id
    ));
    let graph = flow::lower(&p, f.body.as_ref().unwrap());
    let mut continue_targets: Vec<_> = graph
        .blocks
        .iter()
        .filter(|b| b.op == "continue")
        .map(|b| graph.blocks[b.successors[0]].op)
        .collect();
    continue_targets.sort_unstable();
    assert_eq!(continue_targets, ["range-step", "while"]);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(p, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}

#[test]
fn invalid_transfers_and_types_are_rejected_before_execution() {
    for (source, expected) in [
        ("fn main() { break; }", "outside of a loop"),
        ("fn main() { continue; }", "outside of a loop"),
        ("fn main() { if (1) {} }", "expected `bool`"),
        ("fn main() { while (1) {} }", "expected `bool`"),
        ("fn main() { for x in 1.0..2.0 {} }", "range bounds must be integers"),
        ("fn main() { for x in 0..2 { x = 1; } }", "immutable variable"),
    ] {
        let errors = checked(source).unwrap_err();
        assert!(errors.iter().any(|d| d.message.contains(expected)), "{errors:?}");
    }
}

#[test]
fn reloaded_definition_gets_new_execution_plan_for_the_same_symbol() {
    let before = checked("fn main() -> int { while (true) { return 7; } return 0; }").unwrap();
    let after = checked("fn main() -> int { if (true) { return 19; } return 0; }").unwrap();
    assert_eq!(before.main_key(), after.main_key());
    let mut vm = Vm::new(BufferHost::new());
    vm.load(before, false).unwrap();
    assert_eq!(vm.run().unwrap(), 7);
    vm.load(after, true).unwrap();
    assert_eq!(vm.run().unwrap(), 19);
}
