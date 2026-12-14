use wang_core::{
    driver::build_sources,
    ownership::{check, E_BORROW_ESCAPE},
};

const GOOD: &str = include_str!("../../../tests/f2-borrow-retention.test.wang");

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
    let span = problems[0].span.expect("precise stored value span");
    assert_eq!(&source[span.start as usize..span.end as usize], expected);
}

#[test]
fn references_cannot_be_stored_in_globals_fields_or_indices() {
    reject(
        "var saved = new Cell { n: 0 };
        fn leak(input: Cell) { saved = input; }",
        "input",
    );
    reject(
        "class Holder { ptr: Cell; }
        fn leak(input: Cell) {
            let holder = new Holder { ptr:new Cell {n:0} };
            holder.ptr = input;
        }",
        "input",
    );
    reject(
        "fn leak(input: Cell) {
            let list:List<Cell> = List.New();
            list.Push(new Cell {n:0});
            let alias = input;
            list[0] = alias;
        }",
        "alias",
    );
}

#[test]
fn resolved_mutators_reject_retained_payloads() {
    reject(
        "fn leak(input: Cell) {
            let target:List<Cell> = List.New();
            let alias = input;
            target.Insert(0, alias);
        }",
        "alias",
    );
    reject(
        "fn leak(input: Cell, choose: bool) {
            let target:Map<string,Cell> = Map.New();
            let value = match (choose) { true => input, false => new Cell { n: 0 } };
            target.Set(\"saved\", value);
        }",
        "value",
    );
    reject(
        "fn leak(input: bytes) {
            let target:Queue<memview> = Queue.New();
            target.Enqueue(input.View());
        }",
        "input.View()",
    );
}

#[test]
fn scalar_and_independent_values_can_be_stored_and_unrelated_methods_can_borrow() {
    let issues = analyse(GOOD);
    assert!(issues.is_empty(), "{issues:?}");
}
