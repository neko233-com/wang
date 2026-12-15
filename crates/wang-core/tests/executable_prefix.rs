use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, Jump, Statement};

#[test]
fn checked_prefix_retains_transfer_operands_and_leaves_inspection_full() {
    let project = build_sources("main.wang", &[("main.wang".into(), r#"
        fn choose(flag: bool) -> int {
            for i in 0..2 {
                { continue; Io.Println(1); }
                Io.Println(2);
            }
            if (flag) { return 4; } else { return 5; }
            { return 6; }
            Io.Println(3);
        }
        fn main() { Io.Println(choose(true)); }
    "#.into())]).unwrap();
    let f = &project.functions[&format!("m{}::choose", project.entry)];
    let full = executable_body(&project, f).unwrap().unwrap();
    assert_eq!(full.instructions.len(), 4);
    assert_eq!(full.executable_prefix().len(), 3);
    let Statement::Range { body, .. } = &full.instructions[0].op else { panic!("range") };
    assert_eq!((body.instructions.len(), body.executable_prefix().len()), (2, 1));
    let Statement::Scope(inner_loop) = &body.instructions[0].op else { panic!("scope") };
    assert!(matches!(inner_loop.executable_prefix()[0].op, Statement::Jump(Jump::Continue(_))));
    assert_eq!((inner_loop.instructions.len(), inner_loop.executable_prefix().len()), (2, 1));
    // Both arms return, but this narrowly scoped operation does not synthesize
    // branch joins or reason about conditions.
    let Statement::Scope(return_scope) = &full.executable_prefix()[2].op else { panic!("scope") };
    assert!(matches!(return_scope.executable_prefix()[0].op, Statement::Return(Some(_))));
    assert!(matches!(full.instructions[3].op, Statement::Evaluate(_)));
    let graph = wang_core::flow::lower(&project, f.body.as_ref().unwrap());
    assert_eq!(graph.blocks.iter().filter(|node| node.op == "eval").count(), 3);
}

#[test]
fn lexical_dead_source_is_still_checked() {
    let errors = build_sources(
        "main.wang",
        &[("main.wang".into(), "fn main() { return; let bad: int = true; }".into())],
    )
    .unwrap_err();
    assert!(errors.iter().any(|d| d.message.contains("type mismatch")), "{errors:?}");
}
