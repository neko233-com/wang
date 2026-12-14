use std::sync::Arc;

use wang_core::{
    driver::build_sources,
    ir::{executable_body, packed_record_init, Place, Statement, StoreValue},
    BufferHost, Span, Value, Vm,
};

const SOURCE: &str = include_str!("../../../tests/checked-mutable-packed-local-records.test.wang");

fn check(
    source: &str,
) -> Result<Arc<wang_core::checker::CheckedProject>, Vec<wang_core::Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn replacement_keeps_one_layout_and_only_two_ordered_operands() {
    let project = check(SOURCE).unwrap();
    let module = project.entry;
    let function = &project.functions[&format!("m{module}::replace")];
    let body = executable_body(&project, function).unwrap().unwrap();
    let Statement::Bind { init, .. } = &body.instructions[0].op else {
        panic!("expected packed binding");
    };
    let Statement::Assign(store) = &body.instructions[2].op else {
        panic!("expected checked packed Store");
    };
    let Place::PackedRecord {
        declaration,
        layout,
        index,
    } = store.destination()
    else {
        panic!("missing checked packed destination");
    };
    assert_eq!(declaration, init.id);
    assert_eq!(
        layout,
        packed_record_init(&project, init).unwrap().unwrap().layout
    );
    assert_eq!(
        (layout.stride(), layout.align(), layout.bytes()),
        (12, 4, 24)
    );
    assert!(matches!(store.value_plan(), StoreValue::Set(rhs) if rhs.id == store.rhs.id));
    assert_eq!(
        store.operands().map(|e| e.id).collect::<Vec<_>>(),
        [store.rhs.id, index.id],
    );
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "1212\n");
}

#[test]
fn invalid_index_reports_the_whole_store_target_span_and_does_not_poison_vm() {
    let source = r#"
struct Point { x: int32; }
fn replace(index: int) -> int32 {
    var rows: [Point; 2] = [new Point { x: 4 }, new Point { x: 5 }];
    rows[index] = new Point { x: 7 };
    return rows[index].x;
}
fn main() {}
"#;
    let project = check(source).unwrap();
    let module = project.entry;
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    let target = "rows[index]";
    let begin = source.find(target).unwrap();
    for index in [i64::MIN, -1, 2, i64::MAX] {
        let errors = vm
            .run_function(module, "replace", vec![Value::Int(index)])
            .unwrap_err();
        assert!(
            errors.iter().any(|e| {
                e.span == Some(Span::new(begin, begin + target.len()))
                    && e.message
                        .contains("packed record array index out of bounds")
            }),
            "{errors:?}"
        );
    }
    assert!(matches!(
        vm.run_function(module, "replace", vec![Value::Int(1)])
            .unwrap(),
        Value::Int(7)
    ));
}

#[test]
fn rejected_writes_cannot_widen_the_checked_packed_place() {
    let prefix = "struct Point { x: int32; } struct Other { x: int32; }";
    let mutable = "var rows: [Point; 1] = [new Point { x: 1 }];";
    let frozen = "let rows: [Point; 1] = [new Point { x: 1 }];";
    let target = "rows[0]";
    for (decl, statement, needle, code) in [
        (
            frozen,
            "rows[0] = new Point { x: 2 };",
            target,
            "E_PACKED_LOCAL_IMMUTABLE",
        ),
        (
            mutable,
            "rows[0] += new Point { x: 2 };",
            target,
            "E_PACKED_LOCAL_UPDATE",
        ),
        (mutable, "rows[0].x = 2;", "rows[0].x", "readonly"),
        (
            mutable,
            "rows[0] = new Other { x: 2 };",
            "new Other { x: 2 }",
            "type mismatch",
        ),
        (mutable, "rows = rows;", "rows = rows", "E_PACKED_LOCAL_USE"),
        (mutable, "Io.Println(rows);", "rows);", "E_PACKED_LOCAL_USE"),
        (
            mutable,
            "let leak: any = rows;",
            "rows;",
            "E_PACKED_LOCAL_USE",
        ),
        (
            mutable,
            "let index: uint64 = 0; rows[index] = new Point { x: 2 };",
            "rows[index]",
            "E_PACKED_LOCAL_INDEX",
        ),
    ] {
        let source = format!("{prefix} fn main() {{ {decl} {statement} }}");
        let span_begin = source.find(needle).unwrap();
        let expected = Span::new(span_begin, span_begin + needle.len());
        let errors = check(&source).unwrap_err();
        assert!(
            errors.iter().any(|d| {
                (d.code.as_deref() == Some(code) || d.message.contains(code))
                    && d.span
                        .is_some_and(|s| s.start >= expected.start && s.end <= expected.end)
            }),
            "{statement}: {errors:?}"
        );
    }
    for stmt in [
        format!("async fn worker() {{ {mutable} }} fn main() {{}}"),
        format!("@NoPanic fn worker() {{ {mutable} }} fn main() {{}}"),
        format!("fn worker() {{ if (true) {{ {mutable} }} }} fn main() {{}}"),
        format!("fn main() {{ var rows: [Point; 9] = []; }}"),
        format!("fn worker() {{ {mutable} rows[0] = new Point {{ x: 2 }}; }} fn main() {{ let t = Task.LaunchFallible(worker); }}"),
    ] {
        let errors = check(&format!("{prefix} {stmt}")).unwrap_err();
        assert!(errors.iter().any(|d| d.code.as_deref().is_some_and(|code| {
            code.starts_with("E_PACKED_LOCAL_") || code.starts_with("E_TASK_")
        })), "{stmt}: {errors:?}");
    }
}
