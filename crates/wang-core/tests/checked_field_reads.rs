use std::sync::Arc;
use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, FieldPlan, Statement};
use wang_core::{BufferHost, CheckedProject, Vm};

fn project(reverse: bool) -> Arc<CheckedProject> {
    let imports = if reverse {
        r#"import "other.wang" as b; import "cells.wang" as a;"#
    } else {
        r#"import "cells.wang" as a; import "other.wang" as b;"#
    };
    let entry = format!(
        r#"{imports}
        fn read_global() -> int {{ return a.Total; }}
        fn read_instance() -> int {{ return a.Current().score; }}
        fn main() {{
            Io.Println(read_global());
            Io.Println(read_instance());
            Io.Println(a.Tag.Ready);
            Io.Println(b.Total);
        }}"#
    );
    let cells = if reverse {
        r#"
        pub class Cell { score: int; other: int; }
        hot var shared: Cell = new Cell { score: 999, other: 2 };
        pub fn Current() -> Cell { return shared; }
        pub let Total: int = 87;
        pub enum Tag { Ready = 23 }
        "#
    } else {
        r#"
        pub class Cell { other: int; score: int; }
        hot var shared: Cell = new Cell { other: 1, score: 37 };
        pub fn Current() -> Cell { return shared; }
        pub let Total: int = 17;
        pub enum Tag { Ready = 4 }
        "#
    };
    build_sources(
        "main.wang",
        &[
            ("main.wang".into(), entry),
            ("cells.wang".into(), cells.into()),
            ("other.wang".into(), "pub let Total: int = 101;".into()),
        ],
    )
    .unwrap()
}

fn result_field<'a>(project: &'a CheckedProject, name: &str) -> FieldPlan<'a, 'a> {
    let key = format!("m{}::{name}", project.entry);
    let body = executable_body(project, &project.functions[&key]).unwrap().unwrap();
    let Statement::Return(Some(expr)) = &body.instructions[0].op else {
        panic!("expected return");
    };
    FieldPlan::lower(project, expr).unwrap()
}

#[test]
fn field_reads_follow_new_module_and_slot_identity_across_reload() {
    let before = project(false);
    let after = project(true);

    let FieldPlan::Global { module: old, name: "Total" } =
        result_field(&before, "read_global") else { panic!("expected old global") };
    let FieldPlan::Global { module: new, name: "Total" } =
        result_field(&after, "read_global") else { panic!("expected new global") };
    assert_ne!(old, new, "the fixtures must renumber the module");
    let FieldPlan::Instance(left) =
        result_field(&before, "read_instance") else { panic!("expected old field") };
    let FieldPlan::Instance(right) =
        result_field(&after, "read_instance") else { panic!("expected new field") };
    assert_eq!((left.definition.module, right.definition.module), (old, new));
    assert_eq!((left.slot().unwrap().index, right.slot().unwrap().index), (1, 0));

    let mut vm = Vm::new(BufferHost::new());
    vm.load(before, false).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "17\n37\n4\n101\n");
    vm.load(after, true).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "87\n37\n23\n101\n");
}

#[test]
fn opaque_and_unknown_members_still_fail_normal_checking() {
    for (source, reason) in [
        (
            "fn main() { let item: any = 1; Io.Println(item.score); }",
            "type `any` has no field `score`",
        ),
        (
            "class Cell { other: int; } fn main() { let item = new Cell { other: 7 }; Io.Println(item.score); }",
            "has no field `score`",
        ),
    ] {
        let diagnostics =
            build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
        assert!(diagnostics.iter().any(|d| d.message.contains(reason)), "{diagnostics:?}");
    }
}
