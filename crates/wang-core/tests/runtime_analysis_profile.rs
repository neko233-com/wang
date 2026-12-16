use wang_core::{driver::build_sources, AnalysisSink, AnalysisState, Host, Value, Vm};

struct InspectingHost {
    analysis: AnalysisSink,
    during: Option<AnalysisState>,
}

impl Host for InspectingHost {
    fn print(&mut self, _text: &str) {}
    fn eprint(&mut self, _text: &str) {}
    fn now_ms(&mut self) -> i64 {
        0
    }

    fn call_extern(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        if name != "inspect_analysis" || !args.is_empty() || self.during.is_some() {
            return Err("unexpected host probe".to_owned());
        }
        self.during = Some(self.analysis.snapshot());
        Ok(Value::Int(5))
    }
}

fn counts(state: &AnalysisState) -> Vec<(&str, u64)> {
    let mut rows = state
        .profile
        .iter()
        .map(|row| (row.name.as_str(), row.calls))
        .collect::<Vec<_>>();
    rows.sort_unstable();
    rows
}

#[test]
fn active_analysis_exposes_only_completed_profile_rows_and_freezes_terminal_report() {
    let analysis = AnalysisSink::new();
    let mut vm = Vm::new(InspectingHost {
        analysis: analysis.clone(),
        during: None,
    });
    vm.attach_analysis(analysis.clone());
    let starting = analysis.snapshot();
    assert_eq!(starting.status, "starting");
    assert!(starting.profile.is_empty());

    let source = r#"
        extern fn inspect_analysis() -> int64;
        fn completed_helper() -> int64 { return 7; }
        fn active_helper() -> int64 { return inspect_analysis(); }
        fn main() -> int64 {
            let completed = completed_helper();
            let live = active_helper();
            return completed + live;
        }
    "#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 12);

    let during = vm.host().during.take().expect("checked host callback ran");
    assert_eq!(during.status, "running");
    assert_eq!(during.stack, ["m0::main", "m0::active_helper"]);
    assert_eq!(during.calls, 3);
    assert_eq!(counts(&during), [("m0::completed_helper", 1)]);

    let terminal = analysis.snapshot();
    assert_eq!(terminal.status, "exited");
    assert!(terminal.stack.is_empty());
    assert_eq!(terminal.exit_code, Some(12));
    assert_eq!(
        counts(&terminal),
        [
            ("m0::active_helper", 1),
            ("m0::completed_helper", 1),
            ("m0::main", 1)
        ]
    );

    // Rebinding a fresh profiler is not a new active run: the previously
    // completed report must remain available and must not follow the new sink.
    vm.enable_profiler();
    assert!(vm.profiler().unwrap().report().is_empty());
    let after_rebind = analysis.snapshot();
    assert_eq!(after_rebind.status, "exited");
    assert_eq!(counts(&after_rebind), counts(&terminal));
}
