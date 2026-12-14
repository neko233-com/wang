use wang_core::{driver::build_sources, AnalysisSink, BufferHost, Span, Value, Vm};

const FIXTURE: &str = include_str!("../../../tests/checked-register-match.test.wang");
const TRAPS: &str = include_str!("../../../tests/fixtures/checked-register-match-traps.wang");

#[test]
fn scalar_match_dispatches_on_existing_operations_in_real_source_vm() {
    let project = build_sources("main.wang", &[("main.wang".into(), FIXTURE.into())]).unwrap();
    let sink = AnalysisSink::new();
    let mut vm = Vm::new(BufferHost::new());
    vm.attach_analysis(sink.clone());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "18\n");
    // Four action_score, four Bool guard helpers, one range and two
    // while functions, two Bool dispatches, and three UInt64 dispatches.
    assert_eq!(sink.snapshot().register_calls, 16);
}

#[test]
fn scalar_match_traps_keep_exact_spans_and_never_retry_or_visit_later_arms() {
    let project = build_sources("main.wang", &[("main.wang".into(), TRAPS.into())]).unwrap();
    let module = project.entry;
    for (action, trace, trap) in [
        (0, "1\n2\n", "20 / note(2, divisor)"),
        (1, "1\n3\n", "20 / note(3, divisor)"),
    ] {
        let start = TRAPS.find(trap).unwrap();
        let sink = AnalysisSink::new();
        let mut vm = Vm::new(BufferHost::new());
        vm.attach_analysis(sink.clone());
        vm.load(project.clone(), false).unwrap();
        let errors = vm
            .run_function(module, "route", vec![Value::Int(action), Value::Int(0)])
            .unwrap_err();
        assert!(
            errors.iter().any(|error| {
                error.message.contains("division by zero")
                    && error.span == Some(Span::new(start, start + trap.len()))
            }),
            "{errors:?}"
        );
        assert_eq!(vm.host().out, trace);
        let analysis = sink.snapshot();
        assert_eq!(analysis.register_calls, 1);
        assert_eq!(analysis.calls, 3);
        assert!(analysis.stack.is_empty());
        assert!(matches!(
            vm.run_function(module, "route", vec![Value::Int(7), Value::Int(1)])
                .unwrap(),
            Value::Int(9)
        ));
        assert_eq!(sink.snapshot().register_calls, 2);
    }
}

#[test]
fn scalar_match_keeps_unadmitted_forms_on_the_existing_structured_path() {
    let source = r#"
        fn no_wildcard(flag: bool) -> int {
            return match (flag) { true => 1, false => 2 };
        }
        fn text(input: int) -> int {
            return match ("go") { "go" => input, _ => 0 };
        }
        fn aggregate(input: int) -> int {
            return match ([1, 2]) { [1, 2] => input, _ => 0 };
        }
        fn unsupported_arm(input: int) -> int {
            return match (input) { 0 => Math.Iabs(input), _ => 42 };
        }
        fn main() {
            Io.Println(no_wildcard(false));
            Io.Println(text(4));
            Io.Println(aggregate(5));
            Io.Println(unsupported_arm(7));
        }
    "#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let sink = AnalysisSink::new();
    let mut vm = Vm::new(BufferHost::new());
    vm.attach_analysis(sink.clone());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "2\n4\n5\n42\n");
    assert_eq!(sink.snapshot().register_calls, 0);
}
