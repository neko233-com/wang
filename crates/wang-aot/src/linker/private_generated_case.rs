//! Focused private runner. Construct actual test-mode Wang objects, then use
//! the normal PE writer with a separate, never shipped runtime object.
use super::{coff, WindowsSubsystem};
use crate::{select_tests, tests::in_memory_build, AotCompiler};
use std::path::PathBuf;

fn object(source: &str, instrument: bool, consume: bool) -> Result<Vec<u8>, String> {
    let build = in_memory_build(source);
    let entries = select_tests(&build.program, None)?;
    assert!(!entries.is_empty());
    let mut compiler = AotCompiler::new(&build, false, None, entries, false)?;
    if instrument {
        compiler.enable_private_cases(consume)?;
    }
    let (bytes, thunks, _) = compiler.compile()?;
    assert!(thunks.is_empty());
    Ok(bytes)
}

fn link_cases(cases: &[(&str, &str)], consume: bool) {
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
        let code = object(source, true, consume).unwrap();
        let normal = object(source, false, false).unwrap();
        for symbol in [
            "wang_probe_case_begin",
            "wang_probe_case_end",
            if consume { "wang_probe_case_ctx_v1" } else { "wang_probe_case_rollback" },
        ] {
            let has = |data: &[u8]| data.windows(symbol.len()).any(|x| x == symbol.as_bytes());
            assert!(has(&code) && !has(&normal), "unexpected case import {symbol}");
        }
        if consume {
            let run = b"wang_probe_case_run_v1";
            assert!(code.windows(run.len()).any(|s| s == run));
            assert!(!normal.windows(run.len()).any(|s| s == run));
            let rollback = b"wang_probe_case_rollback";
            assert!(!code.windows(rollback.len()).any(|s| s == rollback));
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

    link_cases(&[("init", init), ("body", body), ("worker", worker)], false);
    for source in [
        "@test fn bad() { let t = Task.AfterMs(10); t.Join(); }",
        "fn scoped_job() {} @test fn bad() { let t = Task.LaunchFallible(scoped_job); t.Join(); }",
        "fn hold(x: Arc<int>) {} @test fn bad() { let n: int = 7; let x: Arc<int> = Arc.New(n); let t = Task.Launch(hold, x); t.Join(); }",
    ] {
        let reason = object(source, true, false).unwrap_err();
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
    link_cases(&[("linked", linked)], false);
}

#[test]
#[ignore = "scripts/verify-windows-private-generated-cases.ps1 -ArcOnly owns the jobs"]
fn self_link_private_arc_cases() {
    let common = r#"
        fn work(a: Arc<int64>, b: Arc<int64>, left: int64, right: int64) {
            Assert(a.Get() == 7 && b.Get() == 8 && left == 9 && right == 10);
            Io.Println("worker");
        }
        fn fail_operand() -> int64 {
            Panic("capture primary");
            return 0;
        }
        fn forbidden() -> int64 {
            Io.Println("forbidden operand");
            return 0;
        }
    "#;
    let init = format!("{common}{}", r#"
        let early: Task = Task.Launch(work, Arc.New(7 as int64), Arc.New(8 as int64),
                                     fail_operand(), forbidden());
        let late: int64 = forbidden();
        @test fn a_init() { Io.Println("forbidden body"); }
    "#);
    let partial = format!("{common}{}", r#"
        @test fn a_arc() {
            let saved: Arc<int64> = Arc.New(7);
            let job = Task.Launch(work, saved, Arc.New(fail_operand()), forbidden(), forbidden());
            Io.Println("forbidden tail");
        }
        @test fn b_recovered() { Io.Println("recovered"); }
    "#);
    let body = format!("{common}{}", r#"
        @test fn a_arc() {
            let saved: Arc<int64> = Arc.New(7);
            let baseline = saved.StrongCount();
            let job = Task.Launch(work, saved, Arc.New(8 as int64), 9 as int64, 10 as int64);
            let alias = job;
            if job.Join() {
                Assert(alias.IsCompleted() && !alias.IsFailed());
                Io.Println("joined");
            } else {
                Assert(!alias.Join() && alias.IsFailed() && !alias.IsCompleted());
                Io.Println("failed receipt");
            }
            Assert(job.IsDone() && !alias.IsCancelled() && !alias.Cancel());
            Assert(saved.StrongCount() == baseline && saved.Get() == 7);
        }
        @test fn b_recovered() { Io.Println("recovered"); }
    "#);
    link_cases(&[("arc-init", &init), ("arc-partial", &partial), ("arc-body", &body)], true);
    for invocation in [
        "Task.Launch(worker, fresh())",
        "Task.Launch(worker, saved.Clone())",
        "Task.LaunchWith(Cancel.Token(), worker, saved)",
        "Task.LaunchScoped(worker, saved)",
        "Task.Launch(nested, saved)",
        "Task.Launch(mixed, saved, ch)",
    ] {
        let source = format!(r#"
            fn worker(a: Arc<int64>) {{}}
            fn fresh() -> Arc<int64> {{ return Arc.New(8); }}
            fn nested(a: Arc<int64>) {{ let child = Task.Launch(worker, a); }}
            fn mixed(a: Arc<int64>, ch: Channel<int64>) {{}}
            @test fn denied() {{
                let saved: Arc<int64> = Arc.New(7);
                let ch: Channel<int64> = Channel.Create(1);
                let t = {invocation};
                t.Join();
            }}
        "#);
        let reason = object(&source, true, true).unwrap_err();
        assert!(reason.starts_with("private case probe "), "{invocation}: {reason}");
    }
}
