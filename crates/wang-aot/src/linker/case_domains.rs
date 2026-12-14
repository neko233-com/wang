//! Tests compile real checked global initializers and native @test entry
//! points. Only the ignored test can link a private, explicitly supplied PE.
use super::{coff, embedded_asset, WindowsSubsystem, RUNTIME_X64_WIN_PREFIX};
use crate::{select_tests, tests::in_memory_build, AotCompiler};
use std::path::PathBuf;

const INIT: &str = r#"
    fn early() -> int { Panic("init primary"); return 0; }
    fn late() -> int { Io.Println("forbidden initializer"); return 1; }
    let first: int = early();
    let second: int = late();
    @test fn alpha() { Io.Println("forbidden body"); }
"#;

const RECEIVE: &str = r#"
    fn worker(ready: Channel<int>, gate: Channel<int>) {
        ready.TrySend(1);
        gate.Receive();
        Io.Println("forbidden worker tail");
    }
    fn fail_body() { Panic("body primary"); Io.Println("forbidden helper"); }
    @test fn alpha() {
        let ready: Channel<int> = Channel.Create(1);
        let gate: Channel<int> = Channel.Create(1);
        let job = Task.Launch(worker, ready, gate);
        fail_body();
        Io.Println("forbidden tail");
    }
    @test fn beta() { Io.Println("next case"); }
"#;

const FINITE: &str = r#"
    fn finite(out: Channel<int>) { out.TrySend(1); }
    @test fn alpha() {
        let out: Channel<int> = Channel.Create(1);
        let job = Task.Launch(finite, out);
    }
    @test fn beta() { Io.Println("next case"); }
"#;

fn programs() -> [(&'static str, String); 5] {
    [
        ("init", INIT.into()),
        ("receive", RECEIVE.into()),
        ("send", RECEIVE.replace("gate.Receive();", "gate.TrySend(2); gate.Send(3);")),
        ("finite", FINITE.into()),
        ("long", format!(r#"@test fn alpha() {{ Panic("left\0{}"); }}"#, "x".repeat(1100))),
    ]
}

fn has(code: &[u8], symbol: &str) -> bool {
    let name = format!("{symbol}\0");
    code.windows(name.len()).any(|s| s == name.as_bytes())
}

fn generate(source: &str, private: bool) -> Vec<u8> {
    let build = in_memory_build(source);
    let entries = select_tests(&build.program, None).unwrap();
    let compiler = if private {
        AotCompiler::case_image(&build, entries)
    } else {
        AotCompiler::new(&build, false, None, entries, false)
    }.unwrap();
    let (code, thunks, _) = compiler.compile().unwrap();
    assert!(thunks.is_empty());
    for hook in ["wang_case_begin_v1", "wang_case_run_v1"] {
        assert_eq!(has(&code, hook), private, "{hook}");
    }
    for hook in ["wang_test_begin", "wang_test_run"] {
        assert_eq!(has(&code, hook), !private, "{hook}");
    }
    if source.contains("Task.Launch") {
        assert_eq!(has(&code, "wang_task_consume_v1"), private);
        assert_eq!(has(&code, "wang_task_spawn"), !private);
        // The private runtime retains success drain. The generated caller
        // must not perform a second/global wait on its failed path.
        assert_eq!(has(&code, "wang_task_drain"), !private);
    }
    code
}

#[test]
fn win64_case_domain_codegen_only_on_private_complete_roots() {
    for (_, source) in programs() {
        generate(&source, true);
        generate(&source, false);
    }
}

#[test]
fn win64_case_domain_refuses_partial_graph_and_any_uncovered_start() {
    let build = in_memory_build(RECEIVE);
    let mut entries = select_tests(&build.program, None).unwrap();
    assert_eq!(entries.len(), 2);
    entries.pop();
    assert!(AotCompiler::case_image(&build, entries).is_err());
    for source in [
        RECEIVE.replace("Task.Launch(worker", "Task.LaunchWith(Cancel.Token(), worker"),
        RECEIVE.replace("Task.Launch(worker", "Task.LaunchScoped(worker"),
        RECEIVE.replace("gate.Receive();", "gate.Close();"),
        RECEIVE.replace("gate.Receive();", "let timer = Task.AfterMs(1);"),
        RECEIVE.replace("fail_body();", "let timer = Task.AfterMs(1); fail_body();"),
        RECEIVE.replace("fail_body();", "let alias = gate; fail_body();"),
        RECEIVE.replace("let job = Task.Launch(worker, ready, gate);", "wang func worker(ready, gate);"),
    ] {
        let build = in_memory_build(&source);
        let entries = select_tests(&build.program, None).unwrap();
        assert!(AotCompiler::case_image(&build, entries).is_err(), "{source}");
    }
}

#[test]
#[ignore = "scripts/verify-windows-case-domains.ps1 supplies isolated matching objects and Jobs"]
fn self_link_case_domains() {
    let allowed = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../build/case-domains").canonicalize().unwrap();
    let dir = PathBuf::from(std::env::var_os("WANG_CASE_TEST_DIR").unwrap()).canonicalize().unwrap();
    assert_eq!(dir.parent(), Some(allowed.as_path()));
    let probe = std::fs::read(dir.join("probe.obj")).unwrap();
    let types = std::fs::read(dir.join("types.obj")).unwrap();
    let stack = std::fs::read(dir.join("stack.obj")).unwrap();
    for (name, source) in programs() {
        let code = generate(&source, true);
        if name == "init" {
            let old = embedded_asset(RUNTIME_X64_WIN_PREFIX).unwrap();
            let path = dir.join("incompatible.exe");
            let reason = coff::link_pe32plus(&[&code, old, &types, &stack], &path,
                WindowsSubsystem::Console).err().unwrap().to_string();
            assert!(reason.contains("wang_case_"), "{reason}");
            assert!(!path.exists());
        }
        std::fs::write(dir.join(format!("{name}.obj")), &code).unwrap();
        coff::link_pe32plus(&[&code, &probe, &types, &stack],
            &dir.join(format!("{name}.exe")), WindowsSubsystem::Console).unwrap();
    }
}
