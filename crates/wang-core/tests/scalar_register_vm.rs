use wang_core::{driver::build_sources, AnalysisSink, BufferHost, Value, Vm};

fn loaded(source: &str) -> (Vm<BufferHost>, AnalysisSink) {
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let sink = AnalysisSink::new();
    let mut vm = Vm::new(BufferHost::new());
    vm.attach_analysis(sink.clone());
    vm.load(project, false).unwrap();
    (vm, sink)
}

#[test]
fn actual_dispatch_preserves_calls_short_circuit_and_lexical_shadowing() {
    let (mut vm, sink) = loaded(include_str!(
        "../../../tests/checked-scalar-register-vm.test.wang"
    ));
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "123\n");
    let state = sink.snapshot();
    // Two select calls, two gate calls and one bundle. Main, the annotated
    // test driver and the three mutating mark calls stay structured.
    assert_eq!(state.register_calls, 5);
    assert_eq!(state.calls, 10);
    assert!(state.stack.is_empty());
}

#[test]
fn register_failure_does_not_retry_or_evaluate_later_operands() {
    let (mut vm, sink) = loaded(
        r#"
        fn later() -> int { Io.Println("later"); return 1; }
        fn checked(n: int) -> int { return 20 / n + later(); }
        fn signed_min(n: int) -> int { return n / -1; }
        fn main() {}
    "#,
    );
    let err = vm
        .run_function(0, "checked", vec![Value::Int(0)])
        .unwrap_err();
    assert!(
        err.iter().any(|d| d.message.contains("division by zero")),
        "{err:?}"
    );
    assert!(
        err.iter()
            .flat_map(|d| d.notes.iter())
            .any(|n| n.contains("checked")),
        "{err:?}"
    );
    assert!(vm.host().out.is_empty());
    assert_eq!(sink.snapshot().register_calls, 1);
    assert!(matches!(
        vm.run_function(0, "checked", vec![Value::Int(2)]).unwrap(),
        Value::Int(11)
    ));
    assert_eq!(vm.host().out, "later\n");
    assert!(matches!(
        vm.run_function(0, "signed_min", vec![Value::Int(i64::MIN)])
            .unwrap(),
        Value::Int(i64::MIN)
    ));
    assert_eq!(sink.snapshot().register_calls, 3);
}

#[test]
fn same_key_live_publication_respects_watcher_and_rebuilds_the_private_program() {
    let source = "fn increase(n: int) -> int { return n + 1; } @ConstEval fn fixed() -> int { return 3; } fn main() { Io.Println(increase(20)); }";
    let (mut vm, sink) = loaded(source);
    assert!(matches!(
        vm.run_function(0, "increase", vec![Value::Int(10)])
            .unwrap(),
        Value::Int(11)
    ));
    assert_eq!(sink.snapshot().register_calls, 1);
    assert!(matches!(
        vm.run_function(0, "fixed", vec![]).unwrap(),
        Value::Int(3)
    ));
    assert_eq!(sink.snapshot().register_calls, 1);
    let watch = vm.reload_slot();
    assert!(matches!(
        vm.run_function(0, "increase", vec![Value::Int(20)])
            .unwrap(),
        Value::Int(21)
    ));
    assert_eq!(sink.snapshot().register_calls, 1);
    let newer = source.replace("n + 1", "n + 2");
    let new_program = build_sources("main.wang", &[("main.wang".into(), newer)]).unwrap();
    Vm::<BufferHost>::publish_reload(&watch, new_program);
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.reload_count, 1);
    assert_eq!(vm.host().out, "22\n");
    assert_eq!(sink.snapshot().register_calls, 1);
    drop(watch);
    assert!(matches!(
        vm.run_function(0, "increase", vec![Value::Int(10)])
            .unwrap(),
        Value::Int(12)
    ));
    assert_eq!(sink.snapshot().register_calls, 2);
}

#[test]
fn a_forward_join_and_an_early_return_both_execute_register_code() {
    let (mut vm, sink) = loaded(
        r#"
        fn choose(flag: bool) -> int {
            if flag { let temporary = 8; } else { return 9; }
            return 7;
        }
        fn main() {}
    "#,
    );
    for (flag, expected) in [(true, 7), (false, 9)] {
        let result = vm
            .run_function(0, "choose", vec![Value::Bool(flag)])
            .unwrap();
        assert!(matches!(result, Value::Int(value) if value == expected));
    }
    assert_eq!(sink.snapshot().register_calls, 2);
}

#[test]
fn mutating_signed_ranges_dispatch_with_lexical_transfers_and_value_copies() {
    let source = include_str!("../../../tests/checked-register-ranges.test.wang");
    let (mut vm, sink) = loaded(source);
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "123344\n");
    let state = sink.snapshot();
    // collect once, count_steps four times, early_exit twice.
    assert_eq!(state.register_calls, 7);
    assert_eq!(state.calls, 15);
    assert!(state.stack.is_empty());
}

#[test]
fn a_trap_on_a_later_iteration_truncates_the_register_frame_without_replay() {
    let (mut vm, sink) = loaded(
        r#"
        fn note(x: int) -> int { Io.Println(x); return x; }
        fn trip(n: int) -> int {
            var total: int = 0;
            let first: int = 0;
            for i in first..n {
                total += 20 / (1 - note(i)) + note(8);
            }
            return total;
        }
        fn main() {}
    "#,
    );
    let error = vm.run_function(0, "trip", vec![Value::Int(4)]).unwrap_err();
    assert!(
        error.iter().any(|d| d.message.contains("division by zero")),
        "{error:?}"
    );
    assert_eq!(vm.host().out, "0\n8\n1\n");
    assert_eq!(sink.snapshot().register_calls, 1);
    assert!(sink.snapshot().stack.is_empty());
    assert!(matches!(
        vm.run_function(0, "trip", vec![Value::Int(1)]).unwrap(),
        Value::Int(28)
    ));
    assert_eq!(vm.host().out, "0\n8\n1\n0\n8\n");
    assert_eq!(sink.snapshot().register_calls, 2);
}

#[test]
fn watch_and_unproven_loop_shapes_use_structured_execution_before_effects() {
    let (mut vm, sink) = loaded(
        r#"
        fn counted(n: int) -> int {
            var count: int = 0;
            for i in 0..n {
                count += 1;
            }
            return count;
        }
        fn open(n: int) -> int {
            var i: int = 0;
            while (i < n) {
                Io.Println(i);
                i += 1;
            }
            return i;
        }
        fn main() {}
    "#,
    );
    for name in ["counted", "open"] {
        assert!(matches!(
            vm.run_function(0, name, vec![Value::Int(4)]).unwrap(),
            Value::Int(4)
        ));
    }
    assert_eq!(sink.snapshot().register_calls, 1);
    assert_eq!(vm.host().out, "0\n1\n2\n3\n");
    let watch = vm.reload_slot();
    assert!(matches!(
        vm.run_function(0, "counted", vec![Value::Int(9)]).unwrap(),
        Value::Int(9)
    ));
    assert_eq!(sink.snapshot().register_calls, 1);
    drop(watch);
    assert!(matches!(
        vm.run_function(0, "counted", vec![Value::Int(9)]).unwrap(),
        Value::Int(9)
    ));
    assert_eq!(sink.snapshot().register_calls, 2);
}

#[test]
fn a_source_range_binding_cannot_modify_the_private_induction_slot() {
    let source = r#"
        fn change(n: int) -> int {
            for index in 0..n { index = 1; }
            return n;
        }
        fn main() {}
    "#;
    let error = build_sources("main.wang", &[("main.wang".into(), source.into())])
        .err()
        .unwrap();
    assert!(
        error
            .iter()
            .any(|item| item.message.contains("immutable variable `index`")),
        "{error:?}"
    );
}

#[test]
fn actual_while_dispatch_preserves_every_guard_effect_and_mixed_lexical_latches() {
    let source = include_str!("../../../tests/checked-register-while.test.wang");
    let (mut vm, sink) = loaded(source);
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "1273112312\n");
    let state = sink.snapshot();
    // sweep, bounded x3, mixed, early x2, and nine guard helper calls.
    assert_eq!(state.register_calls, 16);
    assert_eq!(state.calls, 28);
    assert!(state.stack.is_empty());
}

#[test]
fn a_later_guard_error_does_not_run_its_suffix_replay_the_loop_or_leak_the_frame() {
    let (mut vm, sink) = loaded(
        r#"
        fn note(x: int) -> int { Io.Println(x); return x; }
        fn trip(limit: int) -> int {
            var index: int = 0;
            while (index < limit && note(index) < 20 / (1 - index) && note(8) > 0) {
                index += 1;
            }
            return index;
        }
        fn main() {}
    "#,
    );
    let error = vm.run_function(0, "trip", vec![Value::Int(4)]).unwrap_err();
    assert!(
        error.iter().any(|d| d.message.contains("division by zero")),
        "{error:?}"
    );
    assert_eq!(vm.host().out, "0\n8\n1\n");
    assert_eq!(sink.snapshot().register_calls, 1);
    assert!(sink.snapshot().stack.is_empty());
    assert!(matches!(
        vm.run_function(0, "trip", vec![Value::Int(1)]).unwrap(),
        Value::Int(1)
    ));
    assert_eq!(vm.host().out, "0\n8\n1\n0\n8\n");
    assert_eq!(sink.snapshot().register_calls, 2);
}

#[test]
fn while_requires_a_checked_bool_source_condition() {
    let source = "fn main() { while (4) {} }";
    let error = build_sources("main.wang", &[("main.wang".into(), source.into())])
        .err()
        .unwrap();
    let start = source.find('4').unwrap();
    assert!(
        error.iter().any(
            |item| item.span == Some(wang_core::Span::new(start, start + 1))
                && item.message.contains("expected `bool`")
        ),
        "{error:?}"
    );
}
