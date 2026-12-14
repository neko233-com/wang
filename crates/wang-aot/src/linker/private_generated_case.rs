//! Focused private runner. Construct actual test-mode Wang objects, then use
//! the normal PE writer with a separate, never shipped runtime object.
use super::{coff, WindowsSubsystem};
use crate::{select_tests, tests::in_memory_build, AotCompiler};
use std::path::PathBuf;

fn object(source: &str, instrument: bool) -> Result<Vec<u8>, String> {
    let build = in_memory_build(source);
    let entries = select_tests(&build.program, None)?;
    assert!(!entries.is_empty());
    let mut compiler = AotCompiler::new(&build, false, None, entries, false)?;
    if instrument {
        compiler.enable_private_cases()?;
    }
    let (bytes, thunks, _) = compiler.compile()?;
    assert!(thunks.is_empty());
    Ok(bytes)
}

fn link_cases(cases: &[(&str, &str)]) {
    let permitted = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../build/private-generated-cases")
        .canonicalize()
        .unwrap();
    let root = PathBuf::from(std::env::var_os("WANG_PRIVATE_CASE_DIR").unwrap())
        .canonicalize()
        .unwrap();
    assert_eq!(root.parent(), Some(permitted.as_path()));
    let probe = std::fs::read(root.join("probe.obj")).unwrap();
    let types = std::fs::read(root.join("types.obj")).unwrap();
    let stack = std::fs::read(root.join("stack.obj")).unwrap();

    for &(stem, source) in cases {
        let code = object(source, true).unwrap();
        let normal = object(source, false).unwrap();
        for symbol in [
            "wang_probe_case_begin",
            "wang_probe_case_end",
            "wang_probe_case_rollback",
        ] {
            let has = |data: &[u8]| data.windows(symbol.len()).any(|x| x == symbol.as_bytes());
            assert!(has(&code) && !has(&normal), "unexpected case import {symbol}");
        }
        let drain = b"wang_task_drain";
        assert!(normal.windows(drain.len()).any(|s| s == drain));
        assert!(!code.windows(drain.len()).any(|s| s == drain));
        std::fs::write(root.join(format!("{stem}.obj")), &code).unwrap();
        coff::link_pe32plus(
            &[&code, &probe, &types, &stack],
            &root.join(format!("{stem}.exe")),
            WindowsSubsystem::Console,
        )
        .unwrap();
    }
}

#[test]
#[ignore = "scripts/verify-windows-private-generated-cases.ps1 owns the jobs"]
fn self_link_private_generated_cases() {
    let init = r#"
        let initial: int = setup();
        let skipped: int = tail();
        fn blocked(gate: Channel<int>) {
            gate.Receive();
            Io.Println("forbidden worker");
        }
        fn setup() -> int {
            let gate: Channel<int> = Channel.Create(1);
            let job = Task.Launch(blocked, gate);
            Assert(!job.IsDone());
            Panic("init primary");
            return 1;
        }
        fn tail() -> int { Io.Println("forbidden init"); return 0; }
        @test fn a_init() { Io.Println("forbidden body a"); }
        @test fn b_init() { Io.Println("forbidden body b"); }
    "#;
    let body = r#"
        fn blocked(gate: Channel<int>) {
            gate.Receive();
            Io.Println("forbidden worker");
        }
        @test fn a_body() {
            let gate: Channel<int> = Channel.Create(1);
            let token = Cancel.Token();
            let job = Task.LaunchWith(token, blocked, gate);
            Assert(!job.IsDone());
            Io.Print("partial");
            Panic("body primary");
            Io.Println("forbidden tail");
        }
        @test fn b_recovered() { Io.Println("recovered"); }
    "#;
    let worker = r#"
        fn ordinary(gate: Channel<int>) {
            Panic("worker local");
            Io.Println("forbidden worker");
        }
        @test fn a_worker() {
            let gate: Channel<int> = Channel.Create(1);
            let job = Task.Launch(ordinary, gate);
            Assert(!job.Join());
            Assert(job.IsFailed());
        }
        @test fn b_recovered() { Io.Println("recovered"); }
    "#;

    link_cases(&[("init", init), ("body", body), ("worker", worker)]);
    for source in [
        "@test fn bad() { let t = Task.AfterMs(10); t.Join(); }",
        "fn scoped_job() {} @test fn bad() { let t = Task.LaunchFallible(scoped_job); t.Join(); }",
        "fn hold(x: Arc<int>) {} @test fn bad() { let n: int = 7; let x: Arc<int> = Arc.New(n); let t = Task.Launch(hold, x); t.Join(); }",
    ] {
        let reason = object(source, true).unwrap_err();
        assert!(reason.starts_with("private case probe "), "{reason}");
    }
}

#[test]
#[ignore = "scripts/verify-windows-private-generated-cases.ps1 -LinkedOnly owns the jobs"]
fn self_link_private_linked_cases() {
    let linked = r#"
        fn waiting(gate: Channel<int>) {
            gate.Receive();
            Io.Println("forbidden child tail");
        }
        fn parent(gate: Channel<int>) {
            let child = Task.LaunchScoped(waiting, gate);
        }
        @test fn a_linked() {
            let gate: Channel<int> = Channel.Create(1);
            let token = Cancel.Token();
            let job = Task.LaunchWith(token, parent, gate);
            Assert(!job.IsDone());
            Panic("linked primary");
            Io.Println("forbidden body tail");
        }
        @test fn b_recovered() { Io.Println("recovered"); }
    "#;
    link_cases(&[("linked", linked)]);
}
