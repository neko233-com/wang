use wang_core::driver::build_sources;

const WORKER: &str = "async fn score(n:int32) -> int32 { return n; }";

#[test]
fn result_cannot_be_erased_by_an_alias_or_status_only_launch() {
    let mut accepted = Vec::new();
    for (statement, span) in [
        ("let alias = score;", "score"),
        ("Task.Launch(score, 7);", "score"),
        ("Task.LaunchWith(Cancel.Token(), score, 7);", "score"),
        ("Task.Launch(score(7));", "score(7)"),
        ("Task.LaunchWith(Cancel.Token(), score(7));", "score(7)"),
        ("wang func score(7);", "score(7)"),
    ] {
        let source = format!("{WORKER}\nfn main() {{ {statement} }}");
        let Err(errors) = build_sources("main.wang", &[("main.wang".into(), source.clone())])
        else {
            accepted.push(statement);
            continue;
        };
        assert_eq!(errors.len(), 1, "{statement}: {errors:?}");
        let error = &errors[0];
        assert_eq!(
            error.code.as_deref(),
            Some("E_ASYNC_RESULT_ERASURE"),
            "{error:?}"
        );
        assert!(error.message.contains("int32"), "{error:?}");
        let range = error.span.unwrap();
        assert_eq!(&source[range.start as usize..range.end as usize], span);
    }
    assert!(
        accepted.is_empty(),
        "unchecked result erasure: {accepted:?}"
    );
}

#[test]
fn detached_call_uses_the_resolved_module_not_the_short_name() {
    let source = r#"import "worker.wang" as remote;
        fn score(n:int32) -> int32 { return n; }
        fn main() { wang func score(7); wang func remote.score(8); }"#;
    let result = build_sources(
        "main.wang",
        &[
            ("main.wang".into(), source.into()),
            ("worker.wang".into(), format!("pub {WORKER}")),
        ],
    );
    let Err(errors) = result else {
        panic!("imported async result was dropped");
    };
    assert_eq!(errors.len(), 1, "{errors:?}");
    let error = &errors[0];
    assert_eq!(error.code.as_deref(), Some("E_ASYNC_RESULT_ERASURE"));
    let span = error.span.unwrap();
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        "remote.score(8)"
    );
}

#[test]
fn direct_results_and_existing_unit_continuations_keep_their_contract() {
    let source = format!(
        "{WORKER}
        async fn nested(n:int32) -> int32 {{ return await score(n); }}
        async fn wait_for(task:Task) {{ let done = await task.Join(); }}
        fn unit() {{}}
        fn main() {{
            let low:int32 = nested(-2147483648);
            let high:int32 = score(2147483647);
            let task = Task.Launch(unit);
            let child = Task.LaunchResumable(wait_for, task);
            child.Join();
        }}"
    );
    let project = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
    let key = format!("m{}::wait_for", project.entry);
    assert_eq!(project.continuation(&key).unwrap().sites.len(), 1);
}

#[test]
fn result_worker_does_not_become_a_unit_continuation() {
    let source = format!("{WORKER} fn main() {{ Task.LaunchResumable(score, 1); }}");
    let errors = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code.as_deref(), Some("E_TASK_RESUME_UNPROVEN"));
    assert!(errors[0].message.contains("returning void"));
}
