use wang_core::{
    driver::build_sources,
    ir::{executable_body, packed_record_init, packed_record_read, Statement},
    BufferHost, Value, Vm,
};

const FIXTURE: &str = include_str!("../../../tests/checked-packed-local-record-arrays.test.wang");

#[test]
fn exact_shared_stride_and_value_reads_survive_nested_frames_and_errors() {
    let project = build_sources("main.wang", &[("main.wang".into(), FIXTURE.into())]).unwrap();
    let module = project.entry;
    for (name, rows, bytes) in [("duet", 2, 24), ("octet", 8, 96)] {
        let f = &project.functions[&format!("m{module}::{name}")];
        let body = executable_body(&project, f).unwrap().unwrap();
        let Statement::Bind { init, .. } = &body.instructions[0].op else {
            panic!("missing packed declaration");
        };
        let init_plan = packed_record_init(&project, init).unwrap().unwrap();
        assert_eq!(init_plan.items.len(), rows);
        assert_eq!(init_plan.layout.rows(), rows);
        assert_eq!(init_plan.layout.bytes(), bytes);
        assert_eq!(init_plan.layout.stride(), 12);
        assert_eq!(init_plan.layout.align(), 4);
        let Statement::Return(Some(value)) = &body.instructions[1].op else {
            panic!("missing packed return");
        };
        let read = packed_record_read(&project, value).unwrap().unwrap();
        assert_eq!(read.declaration, init.id);
        assert_eq!(read.layout, init_plan.layout);
    }
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    for index in [-1, 2, i64::MAX] {
        let error = vm
            .run_function(module, "duet", vec![Value::Int(index)])
            .unwrap_err();
        let expr = "rows[index_once(index)]";
        let start = FIXTURE.find(expr).unwrap();
        assert!(
            error.iter().any(|d| {
                d.message
                    .contains("packed record array index out of bounds")
                    && d.span == Some(wang_core::Span::new(start, start + expr.len()))
            }),
            "{error:?}"
        );
    }
    assert!(
        matches!(vm.run_function(module, "duet", vec![Value::Int(0)]).unwrap(),
            Value::Record([x, y, 1, 0]) if x == 4.0_f32.to_bits() && y == (-4.0_f32).to_bits()
        )
    );
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "129\n");
}

#[test]
fn packed_places_do_not_escape_or_fall_through_to_general_arrays() {
    let prefix = "struct Point { x: int32; } struct Other { x: int32; } class Ref { x: int32; }";
    let build = |source: &str| {
        let source = format!("{prefix}\n{source}");
        build_sources("main.wang", &[("main.wang".into(), source)]).unwrap_err()
    };
    for (source, code) in [
        ("fn main() { let rows: [Point; 1] = [new Point { x: 1 }]; Io.Println(rows); }", "E_PACKED_LOCAL_USE"),
        ("fn main() { let rows: [Point; 1] = [new Point { x: 1 }]; let escaped: any = rows; }", "E_PACKED_LOCAL_USE"),
        ("fn main() { let rows: [Point; 1] = [new Point { x: 1 }]; rows[0] = new Point { x: 2 }; }", "E_PACKED_LOCAL_IMMUTABLE"),
        ("fn main() { let rows: [Point; 1] = [new Point { x: 1 }]; rows = rows; }", "E_PACKED_LOCAL_USE"),
        ("fn main() { let rows: [Point; 1] = [new Point { x: 1 }]; let idx: uint64 = 0; let p = rows[idx]; }", "E_PACKED_LOCAL_INDEX"),
        ("fn main() { if (true) { let rows: [Point; 1] = [new Point { x: 1 }]; } }", "E_PACKED_LOCAL_CONTEXT"),
        ("fn main() { let a: [Point; 1] = [new Point { x: 1 }]; let b: [Point; 1] = [new Point { x: 2 }]; let c: [Point; 1] = [new Point { x: 3 }]; }", "E_PACKED_LOCAL_CONTEXT"),
        ("fn main() { let a: [Point; 1] = [new Point { x: 1 }]; let b: [Point; 1] = [new Point { x: 2 }]; let escaped: any = b; }", "E_PACKED_LOCAL_USE"),
        ("fn main() { let a: [Point; 9] = []; }", "E_PACKED_LOCAL_LENGTH"),
        ("fn main() { let a: [Point; 0] = []; }", "E_PACKED_LOCAL_LENGTH"),
        ("fn main() { let a: [Point; 2] = [new Point { x: 1 }]; }", "E_PACKED_LOCAL_INIT"),
        ("fn main() { let a: [Ref; 1] = [new Ref { x: 1 }]; }", "E_FIXED_ARRAY_CONTEXT"),
        ("let a: [Point; 1] = [new Point { x: 1 }]; fn main() {}", "E_FIXED_ARRAY_CONTEXT"),
        ("fn escape(a: [Point; 1]) {} fn main() {}", "E_FIXED_ARRAY_CONTEXT"),
        ("async fn hidden() { let a: [Point; 1] = [new Point { x: 1 }]; } fn main() {}", "E_PACKED_LOCAL_CONTEXT"),
    ] {
        let errors = build(source);
        assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)), "{source}: {errors:?}");
    }
    assert!(
        build("fn main() { let a: [Point; 1] = [new Other { x: 1 }]; }")
            .iter()
            .any(|d| d.message.contains("type mismatch"))
    );
    assert!(
        build("fn main() { let a: [Point] = [new Point { x: 1 }]; }")
            .iter()
            .any(|d| d.message.contains("arrays cannot contain a value struct"))
    );
}

#[test]
fn packed_records_cannot_enter_an_opt_in_failure_scope() {
    let source = r#"
        struct Point { x: int32; }
        fn worker() {
            let rows: [Point; 1] = [new Point { x: 1 }];
            let row = rows[0];
            let x = row.x;
        }
        fn main() { let task = Task.LaunchFallible(worker); }
    "#;
    let diagnostics =
        build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code.as_deref() == Some("E_PACKED_LOCAL_CONTEXT")
                || d.code
                    .as_deref()
                    .is_some_and(|code| code.starts_with("E_TASK_"))),
        "{diagnostics:?}"
    );
}

#[test]
fn paired_game_tables_keep_exact_declaration_layout_and_store_identity() {
    use wang_core::ir::Place;

    let source = include_str!("../../../tests/checked-paired-packed-local-records.test.wang");
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    for (name, sizes, aligns, strides, writes) in [
        ("positions", [24, 24], [4, 4], [12, 12], true),
        ("timestamps", [16, 16], [8, 8], [8, 8], true),
        ("mixed_frame", [12, 16], [4, 8], [12, 8], false),
    ] {
        let fun = &project.functions[&format!("m{}::{name}", project.entry)];
        let body = executable_body(&project, fun).unwrap().unwrap();
        let mut declarations = Vec::new();
        let mut reads = Vec::new();
        let mut stores = Vec::new();
        for inst in body.instructions.iter() {
            match &inst.op {
                Statement::Bind { init, .. } => {
                    if let Some(init_plan) = packed_record_init(&project, init).unwrap() {
                        declarations.push((init.id, init_plan.layout));
                    }
                    if let Some(read) = packed_record_read(&project, init).unwrap() {
                        reads.push((read.declaration, read.layout));
                    }
                }
                Statement::Assign(store) => {
                    if let Place::PackedRecord { declaration, layout, .. } = store.destination() {
                        stores.push((declaration, layout));
                    }
                }
                _ => {}
            }
        }
        let [first, second] = declarations.as_slice() else { panic!("two checked places: {name}"); };
        assert_ne!(first.0, second.0);
        for (i, (_, layout)) in declarations.iter().enumerate() {
            assert_eq!((layout.bytes(), layout.align(), layout.stride()), (sizes[i], aligns[i], strides[i]));
        }
        assert!(reads.contains(first) && reads.contains(second));
        if writes {
            assert_eq!(stores, [*second], "only mutate the current table");
        } else {
            assert!(stores.is_empty());
        }
    }
}
