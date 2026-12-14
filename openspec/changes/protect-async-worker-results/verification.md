# Foshan Windows checker verification

Base `32f310967ee63b26cd513d2b0585d13cc08c0428` accepted all six local erasure cases and the imported detached call. The two negative tests failed; the direct/unit and non-void resumable controls passed.

After the change, all four result tests, four scoped-failure statement tests, and the one selected IR test passed. The latter checks the declared `int32` despite contextual widening and verifies module resolution, ordered operands, unit and synchronous declarations.

```powershell
cargo +stable test --locked --offline -j 2 -p wang-core --test async_result_contract --test fallible_checked_statements
cargo +stable test --locked --offline -j 2 -p wang-core --lib ir::async_call::tests::result_is_declared_before_widening_and_arguments_stay_in_source_order -- --exact
openspec validate protect-async-worker-results --strict
```

An additional temporary integration test checked exactly the existing 29 source fixtures (42 async declarations) with `build_sources`. Every project still has checked resumable tasks. To repeat, save the following as `crates/wang-core/tests/p01_foshan_fixture_check.rs` in a disposable checkout, then run `cargo +stable test --locked --offline -j 2 -p wang-core --test p01_foshan_fixture_check -- --nocapture`. The permanent core tests do not depend on the CLI fixture tree.

```rust
use wang_core::driver::build_sources;
#[test]
fn recheck_resumable_fixtures_only() {
    let mut names = std::fs::read_dir("../wang-cli/tests/support").unwrap()
        .map(|f| f.unwrap().path())
        .filter(|path| {
            let n = path.file_name().unwrap().to_str().unwrap();
            (n.starts_with("resumable_") && n.ends_with(".wang")) || matches!(n, "task_after_ms.wang" | "task_after_ms_dynamic.wang")
        }).collect::<Vec<_>>();
    names.sort();
    assert_eq!(names.len(), 29);
    let mut declarations=0;
    for path in names {
        let source=std::fs::read_to_string(&path).unwrap();
        let p = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap_or_else(|d| panic!("{}: {d:?}", path.display()));
        assert!(p.uses_resumable_tasks(), "{}", path.display());
        declarations += p.functions.values().filter(|f| f.is_async).count();
    }
    eprintln!("29 accepted fixture files / {declarations} async declarations");
}
```

No fixture was executed. No VM scheduling, native execution, archive migration, hot reload or other platform is certified here. The ordinary typed async cutover remains open.
