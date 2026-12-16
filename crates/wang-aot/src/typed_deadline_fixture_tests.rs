//! Authored source bridge tests only; no emitter, real runtime or linker.
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use wang_core::ast::{ExprKind, Stmt};
use wang_core::driver::{self, build_freestanding_win64_deadline_fixture};
use wang_core::manifest::Project;
use wang_core::source::Diagnostic;

const SOURCE: &str = r#"async fn echo(n: int32) -> int32 {
    let deadline: Task = Task.AfterMs(n);
    let ready: bool = await deadline.Join();
    Assert(ready);
    return n;
}
fn main() {
    let task: Task<int32> = Task.Launch(echo, 7);
    let result: int32 = await task;
    Io.Println(result);
}
"#;

struct Fixture {
    root: PathBuf,
    source: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "wang-native-deadline-source-{}-{}", std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        std::fs::create_dir(&root).unwrap();
        let fixture = Self { source: root.join("main.wang"), root };
        std::fs::File::create_new(fixture.root.join("wang.toml")).unwrap()
            .write_all(b"[package]\nname = \"deadline-proof\"\nentry = \"main.wang\"\n").unwrap();
        std::fs::File::create_new(&fixture.source).unwrap().write_all(SOURCE.as_bytes()).unwrap();
        fixture
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.source);
        let _ = std::fs::remove_file(self.root.join("wang.toml"));
        let _ = std::fs::remove_dir(&self.root);
    }
}

fn require_error<T>(outcome: Result<T, Vec<Diagnostic>>, code: &str, message: &str) {
    let Err(diagnostics) = outcome else { panic!("unexpected fixture admission") };
    assert!(diagnostics.iter().any(|d| d.code.as_deref() == Some(code) && d.message == message),
        "expected {code}: {message}; actual {diagnostics:?}");
}

#[test]
fn authored_deadline_fixture_owns_the_exact_checked_build_and_sites() {
    let fixture = Fixture::new();
    let sealed = build_freestanding_win64_deadline_fixture(&fixture.source).unwrap();
    let (build, proof) = sealed.checked();
    let p = &build.program;
    assert_eq!(p.main_key().as_deref(), Some(proof.owner_entry));
    assert_eq!(proof.worker, "m0::echo");
    let root = &p.functions[proof.owner_entry].body.as_ref().unwrap().stmts;
    let [Stmt::Let { init: launch, .. }, Stmt::Let { init: wait, .. }, Stmt::Expr(_)] =
        root.as_slice() else { panic!("root shape") };
    let launch_plan = p.typed_task_launch(launch).unwrap();
    let await_plan = p.typed_task_await(wait).unwrap();
    let ExprKind::Call { args, .. } = &launch.kind else { panic!("launch shape") };
    assert_eq!((proof.launch, proof.capture, proof.target, proof.root_await),
        (launch_plan.site, launch_plan.capture, args[0].id, await_plan.site));
    assert_eq!(await_plan.launch, proof.launch);
    let worker = &p.functions[proof.worker].body.as_ref().unwrap().stmts;
    let [Stmt::Let { init: producer, .. }, Stmt::Let { init: pending, .. },
         Stmt::Expr(assertion), Stmt::Return { value: Some(returned), .. }] =
        worker.as_slice() else { panic!("worker shape") };
    let ExprKind::Call { args: duration, .. } = &producer.kind else { panic!("producer shape") };
    let ExprKind::Await(join) = &pending.kind else { panic!("await shape") };
    let ExprKind::Call { callee, .. } = &join.kind else { panic!("join shape") };
    let ExprKind::Field { base: receiver, .. } = &callee.kind else { panic!("receiver shape") };
    let ExprKind::Call { args: condition, .. } = &assertion.kind else { panic!("assertion shape") };
    assert_eq!([proof.producer, proof.duration, proof.worker_await, proof.join, proof.receiver,
                proof.assertion, proof.condition, proof.returned],
               [producer.id, duration[0].id, pending.id, join.id, receiver.id,
                assertion.id, condition[0].id, returned.id]);

    // A normal ABI2 serialization is only source bytes, not this proof.
    let archive = wang_core::wanglib::encode_for(build, "server").unwrap();
    let refusal = wang_core::wanglib::open_bytes(&archive).err().expect("archive stayed closed");
    assert!(refusal.contains("E_TYPED_TASK_EXECUTOR"), "{refusal}");

    // The model cannot be supplied again from the path or replaced after the
    // seal; a fresh check sees the new source and does not earn a grant.
    std::fs::write(&fixture.source, SOURCE.replace("AfterMs(n)", "AfterMs(0)")).unwrap();
    require_error(build_freestanding_win64_deadline_fixture(&fixture.source),
        "E_TYPED_TASK_LEAF",
        "typed worker must return a bounded pure int32 expression over its parameter, optionally after Assert(false)");
    let (same, same_proof) = sealed.checked();
    assert!(std::ptr::eq(same, build));
    assert_eq!(same_proof.producer, proof.producer);
    assert_eq!(same.program.modules[p.entry].source.text.as_str(), SOURCE);
}

#[test]
fn authored_deadline_fixture_does_not_change_normal_checker_routes() {
    let fixture = Fixture::new();
    let project = Project::discover(&fixture.source).unwrap();
    let leaf_refusal =
        "typed worker must return a bounded pure int32 expression over its parameter, optionally after Assert(false)";
    require_error(driver::build_fresh_cli_source(&project, None), "E_TYPED_TASK_LEAF", leaf_refusal);
    require_error(driver::build_freestanding_win64_source(&fixture.source, None),
        "E_TYPED_TASK_LEAF", leaf_refusal);
    require_error(driver::build_native_source(&fixture.source, None),
        "E_TYPED_TASK_EXECUTOR", "typed tasks require the checked one-shot source VM");
    require_error(build_freestanding_win64_deadline_fixture(&fixture.root),
        "E_TYPED_TASK_EXECUTOR", "typed deadline fixture requires an explicit Win64 MSVC self-link source file");

    // A normal pure worker stays admitted by the old native gate but must not
    // mint the new deadline token, even when the feature is present.
    let pure = SOURCE.replace(
        "    let deadline: Task = Task.AfterMs(n);\n    let ready: bool = await deadline.Join();\n    Assert(ready);\n",
        "",
    );
    std::fs::write(&fixture.source, pure).unwrap();
    assert!(driver::build_freestanding_win64_source(&fixture.source, None).is_ok());
    require_error(build_freestanding_win64_deadline_fixture(&fixture.source),
        "E_TYPED_TASK_LEAF", "typed deadline fixture requires the exact checked continuation");
}
