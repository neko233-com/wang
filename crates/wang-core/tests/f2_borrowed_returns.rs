use wang_core::{
    driver::build_sources,
    ownership::{check, E_BORROW_ESCAPE},
};

const GOOD: &str = include_str!("../../../tests/f2-borrowed-returns.test.wang");

fn analyse(source: &str) -> Vec<wang_core::source::Diagnostic> {
    let files = [("main.wang".into(), source.to_string())];
    let project = build_sources("main.wang", &files)
        .unwrap_or_else(|errors| panic!("ordinary check rejected {source}: {errors:?}"));
    check(&project)
}

fn reject(source: &str, expected: &str) {
    let source = format!("class Cell {{ n: int; }}\n{source}");
    let problems = analyse(&source);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].code.as_deref(), Some(E_BORROW_ESCAPE));
    let span = problems[0].span.expect("precise escaped value span");
    assert_eq!(&source[span.start as usize..span.end as usize], expected);
}

#[test]
fn returns_of_a_parameter_or_method_receiver_are_rejected() {
    reject("fn leak(input: Cell) -> Cell { return input; }", "input");
    reject(
        "class Holder {
            child: Cell;
            fn leak() -> Cell { return self.child; }
        }",
        "self.child",
    );
}

#[test]
fn local_aliases_and_widening_keep_origin_until_overwritten() {
    reject(
        "fn leak(input: Cell) -> any {
            let alias: any = input;
            return alias;
        }",
        "alias",
    );
    reject(
        "fn leak(input: Cell, select: bool) -> Cell {
            let alias = match (select) { true => input, false => new Cell { n: 0 } };
            return alias;
        }",
        "alias",
    );
    reject(
        "fn leak(input: Cell, replace: bool) -> Cell {
            var result = input;
            if (replace) { result = new Cell { n: 4 }; }
            return result;
        }",
        "result",
    );
}

#[test]
fn possible_borrow_on_a_later_iteration_is_not_ignored() {
    reject(
        "fn leak(input: Cell, repeat: bool, stop: bool) -> Cell {
            var current = new Cell { n: 1 };
            while (repeat) {
                let previous = current;
                current = input;
                if (stop) { return previous; }
            }
            return new Cell { n: 0 };
        }",
        "previous",
    );
}

#[test]
fn aggregate_and_known_zero_copy_projections_propagate_provenance() {
    reject(
        "class Holder { inner: Cell; }
        fn leak(input: Cell) -> Holder {
            return new Holder { inner: input };
        }",
        "new Holder { inner: input }",
    );
    reject(
        "fn leak(input: List<Cell>) -> Cell { return input.Get(0); }",
        "input.Get(0)",
    );
    reject(
        "fn leak(input: bytes) -> memview { return input.View().Sub(0, 1); }",
        "input.View().Sub(0, 1)",
    );
}

#[test]
fn copied_owned_return_values_and_reads_are_allowed() {
    let issues = analyse(GOOD);
    assert!(issues.is_empty(), "{issues:?}");
}
