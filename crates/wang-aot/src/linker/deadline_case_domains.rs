//! W4: only the private V2 case constructor can acquire a timer ticket.
//! One ordered W4/W5 PE uses no C substitute for
//! the actual scheduler, test root or worker. See deadline_case_runtime.c.
use super::{coff, WindowsSubsystem};
use crate::{select_tests, tests::in_memory_build, AotCompiler};
use std::path::PathBuf;
use wang_core::ir::{executable_body, Call, Statement};

const DEADLINES: &str = r#"
    fn finite(gate: Channel<int>) {
        let timer = Task.AfterMs(1);
    }
    fn declined(gate: Channel<int>) {
        let ms: int32 = 60001;
        let timer = Task.AfterMs(ms);
    }
    fn later(gate: Channel<int>) {
        let timer = Task.AfterMs(60000);
    }
    @test fn a_finite() {
        let zero = Task.AfterMs(0);
        let gate: Channel<int> = Channel.Create(1);
        let job = Task.Launch(finite, gate);
    }
    @test fn b_range() {
        let delay: int32 = 60001;
        let rejected = Task.AfterMs(delay);
        let gate: Channel<int> = Channel.Create(1);
        let job = Task.Launch(declined, gate);
    }
    @test fn c_cancel() {
        let token = Cancel.Token();
        let gate: Channel<int> = Channel.Create(1);
        let timer = Task.AfterMs(60000);
        let job = Task.LaunchWith(token, later, gate);
        Panic("deadline primary");
        Io.Println("forbidden deadline tail");
    }
    @test fn d_clean() {
        let zero = Task.AfterMs(0);
        Io.Println("after deadlines");
    }

    async fn activate(ms: int32) {
        let timer = Task.AfterMs(ms);
        let done = await timer.Join();
        if done {
            Io.Println("timer ready");
        } else {
            Io.Println("timer declined");
        }
    }
    @test fn e_ready() {
        let first = Task.LaunchResumable(activate, 0);
    }
    @test fn f_declined() {
        let second = Task.LaunchResumable(activate, 60001);
    }
    @test fn g_parked() {
        let ms: int32 = 60000;
        let third = Task.LaunchResumable(activate, ms);
        Panic("frame primary");
        Io.Println("forbidden frame tail");
    }
    @test fn h_clean() {
        Io.Println("after frames");
    }
"#;

fn generate(private: bool) -> Vec<u8> {
    let build = in_memory_build(DEADLINES);
    let entries = select_tests(&build.program, None).unwrap();
    assert_eq!(entries.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>(),
        ["a_finite", "b_range", "c_cancel", "d_clean",
         "e_ready", "f_declined", "g_parked", "h_clean"]);
    assert!(AotCompiler::case_image(&build, entries.clone()).is_err());
    let compiler = if private {
        AotCompiler::linked_case_image(&build, entries)
    } else {
        AotCompiler::new(&build, false, None, entries, false)
    }.unwrap();
    let (code, thunks, _) = compiler.compile().unwrap();
    assert!(thunks.is_empty());
    let has = |symbol: &str| {
        let key = format!("{symbol}\0");
        code.windows(key.len()).any(|s| s == key.as_bytes())
    };
    for symbol in ["wang_case_begin_v2", "wang_case_run_v2", "wang_case_after_ms_v2",
                   "wang_case_child_error_v2", "wang_case_consume_v2", "wang_case_resume_deadline_v2"] {
        assert_eq!(has(symbol), private, "{symbol}");
    }
    assert!(!has("wang_task_join"));
    for symbol in ["wang_task_after_ms", "wang_test_run", "wang_task_drain", "wang_task_spawn_resumable"] {
        assert_eq!(has(symbol), !private, "{symbol}");
    }
    code
}

#[test]
fn win64_linked_deadlines_require_the_exact_role_and_duration() {
    let build = in_memory_build(DEADLINES);
    let p = build.program.as_ref();
    let compiler = AotCompiler::linked_case_image(&build, select_tests(p, None).unwrap()).unwrap();
    let binding = |name: &str| {
        let worker = &p.functions[&format!("m{}::{name}", p.entry)];
        executable_body(p, worker).unwrap().unwrap().instructions.iter().find_map(|i| match &i.op {
            Statement::Bind { name, init } if name == "timer" => Some(init),
            _ => None,
        }).unwrap()
    };
    let root = binding("c_cancel");
    let worker = binding("later");
    let root_ms = &Call::lower(root, &p.resolutions[root.id as usize]).unwrap().arguments()[0];
    let child_ms = &Call::lower(worker, &p.resolutions[worker.id as usize]).unwrap().arguments()[0];
    assert_ne!(root_ms.id, child_ms.id); // both 60,000, never interchangeable
    for (expr, arg, role) in [(root, root_ms, false), (worker, child_ms, true)] {
        let (actual, on_missing) = compiler.case_deadline_route(expr, arg).unwrap();
        assert_eq!((actual, on_missing.is_some()), (role, role));
    }
    assert!(compiler.case_deadline_route(root, child_ms).is_err());
    assert!(compiler.case_deadline_route(worker, root_ms).is_err());
    generate(false);
}

#[test]
fn win64_linked_deadlines_use_one_service_not_an_unproved_helper() {
    generate(true);
    let indirect = format!(r#"
        fn value() -> int32 {{ return 0; }}
        {}
    "#, DEADLINES.replace("Task.AfterMs(0)", "Task.AfterMs(value())"));
    let build = in_memory_build(&indirect);
    let entries = select_tests(&build.program, None).unwrap();
    assert!(AotCompiler::linked_case_image(&build, entries).is_err());
}

#[test]
fn win64_linked_deadlines_require_a_single_checked_frame_and_exact_capture() {
    use wang_core::ast::ExprKind;
    let build = in_memory_build(DEADLINES);
    let p = build.program.as_ref();
    let compiler = AotCompiler::linked_case_image(&build, select_tests(p, None).unwrap()).unwrap();
    let root = &p.functions[&format!("m{}::e_ready", p.entry)];
    let body = executable_body(p, root).unwrap().unwrap();
    let [launch] = body.instructions.as_ref() else { panic!("missing launch") };
    let Statement::Bind { init, .. } = &launch.op else { panic!("missing receipt") };
    let key = compiler.case_frame_key(init).unwrap();
    assert_eq!(key, format!("m{}::activate", p.entry));
    let mut wrong = init.clone();
    let ExprKind::Call { args, .. } = &mut wrong.kind else { panic!("missing target") };
    let [target, capture] = args.as_mut_slice() else { panic!("missing duration") };
    capture.id = target.id;
    assert!(compiler.case_frame_key(&wrong).is_err());
    for source in [
        DEADLINES.replace("let first =", "let another = Task.LaunchResumable(activate, 1); let first ="),
        DEADLINES.replace("Task.AfterMs(ms);\n        let done", "Task.AfterMs(ms + 1);\n        let done"),
    ] {
        assert_ne!(source, DEADLINES);
        let other = in_memory_build(&source);
        let entries = select_tests(&other.program, None).unwrap();
        assert!(AotCompiler::linked_case_image(&other, entries).is_err());
    }
}

#[test]
#[ignore = "single W4/W5 gate supplies a fresh same-source probe, types, stack and owned Jobs"]
fn self_link_deadline_cases() {
    let allowed = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../build/case-domains-linked").canonicalize().unwrap();
    let dir = PathBuf::from(std::env::var_os("WANG_CASE_TEST_DIR").unwrap()).canonicalize().unwrap();
    assert_eq!(dir.parent(), Some(allowed.as_path()));
    let probe = std::fs::read(dir.join("deadline-probe.obj")).unwrap();
    let types = std::fs::read(dir.join("types.obj")).unwrap();
    let stack = std::fs::read(dir.join("stack.obj")).unwrap();
    let code = generate(true);
    std::fs::write(dir.join("deadlines.obj"), &code).unwrap();
    coff::link_pe32plus(&[&code, &probe, &types, &stack],
        &dir.join("deadlines.exe"), WindowsSubsystem::Console).unwrap();
}
