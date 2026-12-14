//! Real generated parent frames. C observation can stop a callback before
//! acknowledgement, but does not simulate returns, terminal publication,
//! root errors or the notification being tested.
use super::{coff, embedded_asset, WindowsSubsystem, RUNTIME_X64_WIN_PREFIX};
use crate::{select_tests, tests::in_memory_build, AotCompiler};
use std::path::PathBuf;

const LINKED: &str = r#"
    fn leaf(ready: Channel<int>, gate: Channel<int>) {
        ready.TrySend(1);
        gate.Receive();
        Io.Println("forbidden leaf tail");
    }
    fn parent(ready: Channel<int>, gate: Channel<int>) {
        let first = Task.LaunchScoped(leaf, ready, gate);
    }
    @test fn alpha() {
        let token = Cancel.Token();
        let ready: Channel<int> = Channel.Create(2);
        let gate: Channel<int> = Channel.Create(1);
        let top = Task.LaunchWith(token, parent, ready, gate);
        Panic("root primary");
        Io.Println("forbidden root tail");
    }
    @test fn beta() { Io.Println("next case"); }
"#;

fn programs() -> [(&'static str, String); 4] {
    [
        ("linked", LINKED.into()),
        ("plain", LINKED.replace("let token = Cancel.Token();", "")
            .replace("Task.LaunchWith(token, parent", "Task.Launch(parent")),
        ("siblings", LINKED.replace("let first =",
            "let sibling = Task.LaunchScoped(leaf, ready, gate); let first =")),
        ("finite", LINKED.replace("gate.Receive();", "")
            .replace(r#"Io.Println("forbidden leaf tail");"#, "")
            .replace(r#"Panic("root primary");"#, "")
            .replace(r#"Io.Println("forbidden root tail");"#, "")),
    ]
}

fn has(code: &[u8], symbol: &str) -> bool {
    let name = format!("{symbol}\0");
    code.windows(name.len()).any(|s| s == name.as_bytes())
}

fn generate(source: &str, private: bool) -> Vec<u8> {
    let build = in_memory_build(source);
    let entries = select_tests(&build.program, None).unwrap();
    assert_eq!(entries.len(), 2);
    assert!(AotCompiler::case_image(&build, entries.clone()).is_err());
    let compiler = if private {
        AotCompiler::linked_case_image(&build, entries)
    } else {
        AotCompiler::new(&build, false, None, entries, false)
    }.unwrap();
    let (code, thunks, _) = compiler.compile().unwrap();
    assert!(thunks.is_empty());
    for hook in ["wang_case_begin_v2", "wang_case_run_v2", "wang_case_consume_v2",
                 "wang_case_child_error_v2", "wang_task_packet_new_v1"] {
        assert_eq!(has(&code, hook), private, "{hook}");
    }
    for hook in ["wang_task_spawn", "wang_task_spawn_scoped", "wang_task_drain", "wang_test_run"] {
        assert_eq!(has(&code, hook), !private, "{hook}");
    }
    assert!(!has(&code, "wang_task_consume_v1"));
    code
}

#[test]
fn win64_linked_domain_bindings_are_opt_in_and_complete() {
    for (_, source) in programs() {
        generate(&source, false);
        generate(&source, true);
    }
    // Two channels have the same ABI type. A swapped expression identity
    // or a different cancellation expression must still fail certification.
    use crate::{ordinary_task::InvocationPlan, TaskLaunch};
    use wang_core::ir::{executable_body, Call, Statement};
    let build = in_memory_build(LINKED);
    let p = build.program.as_ref();
    let entries = select_tests(p, None).unwrap();
    let root = &p.functions[&entries[0].0];
    let body = executable_body(p, root).unwrap().unwrap();
    let binding = |wanted: &str| body.instructions.iter().find_map(|i| match &i.op {
        Statement::Bind { name, init } if name == wanted => Some(init),
        _ => None,
    }).unwrap();
    let expr = binding("top");
    let call = Call::lower(expr, &p.resolutions[expr.id as usize]).unwrap();
    let [token, worker, args @ ..] = call.arguments() else { panic!("missing checked launch") };
    let key = format!("m{}::parent", p.entry);
    let mut compiler = AotCompiler::linked_case_image(&build, entries).unwrap();
    let checked = InvocationPlan::checked(p, &key, args, TaskLaunch::CaseWith(worker, token), true).unwrap();
    assert!(compiler.packet_imports(&checked).unwrap().unwrap().takes_token());
    for edge in [TaskLaunch::CaseWith(worker, binding("token")), TaskLaunch::Ordinary(Some(worker)),
                 TaskLaunch::CaseScoped(worker)] {
        let wrong = InvocationPlan::checked(p, &key, args, edge, true).unwrap();
        assert!(compiler.packet_imports(&wrong).is_err());
    }
    let mut swapped = args.to_vec();
    swapped.swap(0, 1);
    let wrong = InvocationPlan::checked(p, &key, &swapped, TaskLaunch::CaseWith(worker, token), true).unwrap();
    assert!(compiler.packet_imports(&wrong).is_err());
}

#[test]
fn win64_linked_domain_refuses_wrong_owner_token_or_depth() {
    for source in [
        LINKED.replace("Task.LaunchWith(token, parent", "Task.LaunchWith(Cancel.Token(), parent"),
        LINKED.replace("Task.LaunchWith(token, parent", "Task.LaunchScoped(parent"),
        LINKED.replace("Task.LaunchWith(token, parent", "Task.LaunchWith(token, leaf"),
        LINKED.replace("Task.LaunchScoped(leaf", "Task.Launch(leaf"),
        LINKED.replace("Task.LaunchScoped(leaf", "Task.LaunchWith(Cancel.Token(), leaf"),
        LINKED.replace("let first =", "let a = Task.LaunchScoped(leaf, ready, gate);
            let b = Task.LaunchScoped(leaf, ready, gate); let first ="),
        LINKED.replace("gate.Receive();", "let extra = Task.AfterMs(1);"),
        LINKED.replace("let top =", "let shadow = token; let top ="),
        LINKED.replace("fn leaf(", "fn deeper(gate: Channel<int>) { gate.Receive(); } fn leaf(")
            .replace("ready.TrySend(1);", "let nested = Task.LaunchScoped(deeper, gate);"),
    ] {
        let build = in_memory_build(&source);
        let entries = select_tests(&build.program, None).unwrap();
        assert!(AotCompiler::linked_case_image(&build, entries).is_err(), "{source}");
    }
}

#[test]
#[ignore = "scripts/verify-windows-case-domains.ps1 -LinkedOnly owns the matching objects and Jobs"]
fn self_link_linked_cases() {
    let allowed = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../build/case-domains-linked").canonicalize().unwrap();
    let dir = PathBuf::from(std::env::var_os("WANG_CASE_TEST_DIR").unwrap()).canonicalize().unwrap();
    assert_eq!(dir.parent(), Some(allowed.as_path()));
    let probe = std::fs::read(dir.join("probe.obj")).unwrap();
    let types = std::fs::read(dir.join("types.obj")).unwrap();
    let stack = std::fs::read(dir.join("stack.obj")).unwrap();
    for (name, source) in programs() {
        let code = generate(&source, true);
        if name == "linked" {
            let old = embedded_asset(RUNTIME_X64_WIN_PREFIX).unwrap();
            let path = dir.join("bad-link.exe");
            let reason = coff::link_pe32plus(&[&code, old, &types, &stack], &path,
                WindowsSubsystem::Console).err().unwrap().to_string();
            assert!(reason.contains("wang_case_") || reason.contains("wang_task_packet_new_v1"), "{reason}");
            assert!(!path.exists());
        }
        std::fs::write(dir.join(format!("{name}.obj")), &code).unwrap();
        coff::link_pe32plus(&[&code, &probe, &types, &stack],
            &dir.join(format!("{name}.exe")), WindowsSubsystem::Console).unwrap();
    }
}
