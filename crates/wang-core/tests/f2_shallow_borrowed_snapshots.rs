use wang_core::driver::build_sources;
use wang_core::ownership::{self, E_BORROW_ESCAPE, E_BORROW_WRITE};

fn issues(source: &str) -> Vec<(String, String)> {
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    ownership::check(&project).into_iter().map(|issue| {
        let span = issue.span.unwrap();
        let file = issue.file.unwrap();
        (issue.code.unwrap(), file.text[span.start as usize..span.end as usize].to_owned())
    }).collect()
}

#[test]
fn map_and_set_snapshots_do_not_let_borrowed_views_escape() {
    let cases = [
        ("Map<int32,memview>", "input.Values().Get(0)"),
        ("ReadOnlyMap<memview,int32>", "input.Keys().Get(0)"),
        ("Set<memview>", "input.Values().Get(0)"),
        ("ReadOnlySet<memview>", "input.Values().Get(0)"),
    ];
    for (kind, projection) in cases {
        let source = format!("fn leak(input: {kind}) -> memview {{ return {projection}; }} fn main() {{}}");
        assert_eq!(issues(&source), [(E_BORROW_ESCAPE.to_owned(), projection.to_owned())], "{source}");
    }

    let erased = r#"
fn leak(input: ReadOnlyMap<int32,memview>) -> any {
    let alias: any = input.Values();
    return alias;
}
fn main() {}
"#;
    assert_eq!(issues(erased), [(E_BORROW_ESCAPE.to_owned(), "alias".to_owned())]);
}

#[test]
fn fresh_array_shell_is_writable_but_the_projected_view_is_not() {
    let source = r#"
fn check(input: ReadOnlyMap<int32,memview>) {
    let snapshots = input.Values();
    let original = snapshots.Get(0);
    let alias = original.Sub(0, 1);
    let owned = b"x";
    snapshots.Set(0, owned.View());
    alias.Set(0, 1);
}
fn main() {
    let owned = b"a";
    let input: Map<int32,memview> = Map.New();
    input.Set(1, owned.View());
    let read_only: ReadOnlyMap<int32,memview> = input;
    check(read_only);
}
"#;
    assert_eq!(issues(source), [(E_BORROW_WRITE.to_owned(), "alias".to_owned())]);
}

#[test]
fn scalar_snapshots_and_user_methods_do_not_acquire_a_borrow() {
    // No execution entry: in library mode the analyzer covers all own code.
    let source = r#"
class Owner {
    fn Values() -> [memview] {
        let own = b"x";
        return [own.View()];
    }
}
fn scalar_values(input: ReadOnlyMap<int32,int32>) -> [int32] {
    let snapshot = input.Values();
    snapshot.Set(0, 7);
    return snapshot;
}
fn scalar_keys(input: Map<int32,memview>) -> [int32] {
    let snapshot = input.Keys();
    snapshot.Set(0, 7);
    return snapshot;
}
fn scalar_set(input: ReadOnlySet<int32>) -> [int32] {
    let snapshot = input.Values();
    snapshot.Set(0, 7);
    return snapshot;
}
fn named_values(input: Owner) -> [memview] {
    let snapshot = input.Values();
    let view = snapshot.Get(0);
    view.Set(0, 7);
    return snapshot;
}
"#;
    assert!(issues(source).is_empty());
}

const KEEP_VIEW: &str = "fn keep(view: memview) -> bool { return view.Len() > 0; }";

#[test]
fn first_and_where_do_not_export_borrowed_sequence_elements() {
    for (kind, result, expression) in [
        ("List<memview>", "memview", "input.First()"),
        ("[memview]", "any", "input.First(keep)"),
        ("ReadOnlyList<memview>", "any", "input.Where(keep)"),
        ("List<memview>", "memview", "input.Where(keep).First()"),
    ] {
        let source = format!(
            "{KEEP_VIEW}\nfn leak(input: {kind}) -> {result} {{ return {expression}; }}"
        );
        assert_eq!(
            issues(&source),
            [(E_BORROW_ESCAPE.to_owned(), expression.to_owned())],
            "{source}"
        );
    }
}

#[test]
fn where_keeps_a_writable_list_shell_but_its_selected_view_read_only() {
    // Library scope intentionally reaches every local function.
    let source = format!(r#"
{KEEP_VIEW}
fn inspect(input: List<memview>) {{
    let selected = input.Where(keep);
    let alias = selected.First().Sub(0, 1);
    let owned = b"x";
    selected.Set(0, owned.View());
    alias.Set(0, 1);
}}
"#);
    assert_eq!(issues(&source), [(E_BORROW_WRITE.to_owned(), "alias".to_owned())]);
}

#[test]
fn sequence_scalar_copies_and_user_first_where_keep_existing_behavior() {
    let source = r#"
fn positive(value: int32) -> bool { return value > 0; }
fn scalar(input: List<int32>) -> any { return input.First(); }
fn scalar_filter(input: [int32]) -> [int32] {
    let items = input.Where(positive);
    items.Set(0, 9);
    return items;
}
class Owner {
    fn First() -> memview {
        let owned = b"a";
        return owned.View();
    }
    fn Where() -> [memview] {
        let owned = b"b";
        return [owned.View()];
    }
}
fn owned(input: Owner) -> [memview] {
    let first = input.First();
    first.Set(0, 7);
    let selected = input.Where();
    return selected;
}
"#;
    assert!(issues(source).is_empty());
}
