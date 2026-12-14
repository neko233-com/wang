#[allow(dead_code)]
mod support;

use std::{fs, process::Command};

fn assert_opt_in_borrow_error(program: &str) {
    let root = support::exclusive_temp_dir("f2-borrow");
    let source = root.join("probe.wang");
    fs::write(&source, program).expect("write borrowed input fixture");
    let run = |owned: bool| {
        let mut wang = Command::new(env!("CARGO_BIN_EXE_wang"));
        wang.arg("check").arg(&source);
        if owned {
            wang.arg("--ownership");
        }
        wang.output()
    };
    let plain = run(false);
    let owned = run(true);
    fs::remove_file(source).expect("remove borrowed return fixture");
    fs::remove_dir(root).expect("remove borrowed return directory");
    let plain = plain.expect("run ordinary check");
    let owned = owned.expect("run opt-in ownership check");
    assert!(plain.status.success(), "{plain:?}");
    assert!(!owned.status.success(), "{owned:?}");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&owned.stdout),
        String::from_utf8_lossy(&owned.stderr)
    );
    assert!(text.contains("E_BORROW_ESCAPE"), "{text}");
}

#[test]
fn borrowed_return_is_rejected_only_with_ownership_check_enabled() {
    assert_opt_in_borrow_error(
        "class Cell { n: int; }\nfn escape(input: Cell) -> Cell { return input; }\n",
    );
}

#[test]
fn borrowed_store_is_rejected_only_with_ownership_check_enabled() {
    assert_opt_in_borrow_error(
        "class Cell { n: int; }\nfn escape(dst: List<Cell>, input: Cell) { dst.Push(input); }\n",
    );
}

#[test]
fn simultaneous_fixture_writes_are_independent() {
    let barrier = std::sync::Barrier::new(16);
    let directories = std::thread::scope(|threads| {
        let workers = (0..16)
            .map(|id| {
                let barrier = &barrier;
                threads.spawn(move || {
                    barrier.wait();
                    let root = support::exclusive_temp_dir("f2-borrow-simultaneous");
                    let source = root.join("same-name.wang");
                    let marker = format!("fn example_{id}() {{}}");
                    fs::write(&source, &marker).unwrap();
                    assert_eq!(fs::read_to_string(&source).unwrap(), marker);
                    fs::remove_file(source).unwrap();
                    fs::remove_dir(&root).unwrap();
                    root
                })
            })
            .collect::<Vec<_>>();
        workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .collect::<std::collections::BTreeSet<_>>()
    });
    assert_eq!(directories.len(), 16);
}
