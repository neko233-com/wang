use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn assert_opt_in_borrow_error(program: &str) {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let source = std::env::temp_dir().join(format!(
        "wang-f2-borrowed-return-{}-{stamp}.wang",
        std::process::id()
    ));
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
