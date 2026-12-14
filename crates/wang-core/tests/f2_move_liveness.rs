use wang_core::{
    driver::build_sources,
    ownership::{check, E_MOVE_USE},
};

const GOOD: &str = include_str!("../../../tests/f2-ownership-move-liveness.test.wang");

fn analyse(source: &str) -> Vec<wang_core::source::Diagnostic> {
    let files = [("main.wang".into(), source.to_string())];
    let project = build_sources("main.wang", &files)
        .unwrap_or_else(|errors| panic!("ordinary check rejected {source}: {errors:?}"));
    check(&project)
}

fn reject(program: &str, expected_sites: &[&str]) {
    let program = format!("class Cell {{ n: int; }}\n{program}");
    let issues = analyse(&program);
    assert_eq!(issues.len(), expected_sites.len(), "{program}: {issues:?}");
    for (issue, site) in issues.iter().zip(expected_sites) {
        assert_eq!(issue.code.as_deref(), Some(E_MOVE_USE), "{issue:?}");
        assert!(issue.message.contains("before"), "{issue:?}");
        let span = issue.span.expect("precise use span");
        assert_eq!(&program[span.start as usize..span.end as usize], "before");
        assert!(
            program[span.start as usize..].starts_with(site),
            "{issue:?}"
        );
    }
}

#[test]
fn return_reads_the_binding() {
    reject(
        "fn lost() -> Cell {
            let before = new Cell { n: 5 };
            let owned = before;
            return before;
        }",
        &["before;\n        }"],
    );
}

#[test]
fn only_real_branches_restore_a_moved_owner() {
    reject(
        "fn lost(flag: bool) -> int {
            var before = new Cell { n: 5 };
            let owned = before;
            if (flag) { before = new Cell { n: 6 }; }
            return before.n;
        }",
        &["before.n;"],
    );
    reject(
        "fn lost(flag: bool) -> int {
            var before = new Cell { n: 5 };
            let owned = before;
            while (flag) { before = new Cell { n: 6 }; break; }
            return before.n;
        }",
        &["before.n;"],
    );
}

#[test]
fn shadow_does_not_reinitialize_an_outer_owner() {
    reject(
        "fn lost() -> int {
            let before = new Cell { n: 5 };
            {
                let owned = before;
                let before = new Cell { n: 6 };
            }
            return before.n;
        }",
        &["before.n;"],
    );
}

#[test]
fn live_on_first_iteration_is_not_enough() {
    reject(
        "fn lost(limit: int) {
            let before = new Cell { n: 5 };
            for k in 0..limit {
                let owned = before; // for-back
            }
        }",
        &["before; // for-back"],
    );
    reject(
        "fn lost(stop: bool) {
            let before = new Cell { n: 5 };
            while (before.n > 0) {
                let owned = before; // while-back
                if (stop) { break; }
                continue;
            }
        }",
        &["before.n > 0", "before; // while-back"],
    );
    reject(
        "fn lost(stop: bool) -> int {
            let before = new Cell { n: 5 };
            while (stop) {
                let owned = before;
                break;
            }
            return before.n;
        }",
        &["before.n;"],
    );
}

#[test]
fn covering_all_edges_preserves_the_local_move_contract() {
    let issues = analyse(GOOD);
    assert!(issues.is_empty(), "{issues:?}");
}
