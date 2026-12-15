use wang_core::driver::build_sources;
use wang_core::Diagnostic;

fn rejected(source: &str) -> Vec<Diagnostic> {
    build_sources(
        "main.wang",
        &[
            ("main.wang".into(), source.into()),
            ("state.wang".into(), "pub var tally: int = 0;".into()),
        ],
    )
    .unwrap_err()
}

const LAUNCH: &str = "
fn open() {}
fn main() {
    let target = Task.Launch(open);
    let pending = Task.LaunchResumable(worker, target);
    pending.Join();
}
";

fn assert_resume_rejected(source: &str, through: &str, reason: &str) {
    let errors = rejected(source);
    assert_eq!(errors.len(), 1, "{errors:?}");
    let error = &errors[0];
    assert_eq!(error.code.as_deref(), Some("E_TASK_RESUME_UNPROVEN"), "{error:?}");
    assert!(error.message.contains(through), "{error:?}");
    assert!(error.message.contains(reason), "{error:?}");
}

#[test]
fn full_resume_proof_still_checks_write_places_in_roots_and_helpers() {
    let cases = [
        (
            "var tally: int = 0; async fn worker(task: Task) {
                let done = await task.Join(); tally = 7;
            }",
            "::worker",
        ),
        (
            "import \"state.wang\" as state; async fn worker(task: Task) {
                let done = await task.Join(); state.tally = 7;
            }",
            "::worker",
        ),
        (
            "fn make() -> [int] { return [1]; }
             fn set_slot(data: [int]) { data[0] = 7; }
             fn bridge() { let data = make(); set_slot(data); }
             async fn worker(task: Task) { let done = await task.Join(); bridge(); }",
            "::set_slot",
        ),
        (
            "var tally: int = 0; async fn worker(task: Task) {
                let done = await task.Join(); return; tally = 7;
            }",
            "::worker",
        ),
        (
            "var tally: int = 0; fn helper() { return; tally = 7; }
             async fn worker(task: Task) { let done = await task.Join(); helper(); }",
            "::helper",
        ),
    ];
    for (worker, through) in cases {
        // In the indexed case the writer is checked before the array producer:
        // assert the exact rejected edge, not merely eventual failure.
        assert_resume_rejected(&format!("{worker}\n{LAUNCH}"), through, "unguarded aggregate");
    }
}

#[test]
fn resume_proof_does_not_skip_unapproved_await_locations() {
    for worker in [
        "async fn worker(task: Task) {
            let done = await task.Join();
            if (done) { let again = await task.Await(); }
        }",
        "async fn worker(task: Task) {
            let done = await task.Join();
            return;
            let again = await task.Await();
        }",
    ] {
        assert_resume_rejected(&format!("{worker}\n{LAUNCH}"), "::worker", "await");
    }
    assert_resume_rejected(
        &format!(
            "async fn ordinary() -> bool {{ return true; }}
             async fn worker(task: Task) {{ let done = await ordinary(); }}
             {LAUNCH}"
        ),
        "Task.LaunchResumable",
        "checked Task join await",
    );
}

#[test]
fn a_prior_legacy_proof_does_not_mask_a_stricter_resumable_helper_rejection() {
    assert_resume_rejected(
        r#"
        fn shared_check() { Assert(true); }
        fn ordinary_worker() { shared_check(); }
        async fn worker(task: Task) { let done = await task.Join(); shared_check(); }
        fn open() {}
        fn main() {
            let legacy = Task.LaunchFallible(ordinary_worker);
            let target = Task.Launch(open);
            let suspended = Task.LaunchResumable(worker, target);
        }
        "#,
        "::shared_check",
        "assertions",
    );
}

#[test]
fn legacy_still_checks_live_branches_return_values_and_all_launch_sites() {
    for (source, through) in [
        (
            "fn worker(flag: bool) { if (flag) { return; } Math.Abs(1.0); }
             fn main() { let task = Task.LaunchFallible(worker, true); }",
            "::worker",
        ),
        (
            "fn result() -> float64 { return Math.Abs(1.0); }
             fn worker() { let value = result(); }
             fn main() { let task = Task.LaunchFallible(worker); }",
            "::result",
        ),
        (
            "fn worker() { Math.Abs(1.0); }
             fn main() { return; let task = Task.LaunchFallible(worker); }",
            "::worker",
        ),
    ] {
        let errors = rejected(source);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code.as_deref(), Some("E_TASK_FAILURE_UNPROVEN"));
        assert!(errors[0].message.contains(through), "{errors:?}");
        assert!(errors[0].message.contains("Math.Abs"), "{errors:?}");
    }

    let errors = rejected(
        "fn worker() { return; let bad: int = true; }
         fn main() { let task = Task.LaunchFallible(worker); }",
    );
    assert!(errors.iter().any(|d| d.message.contains("type mismatch")), "{errors:?}");
}
