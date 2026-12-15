use std::sync::Arc;
use wang_core::driver::build_sources;
use wang_core::ownership::{self, E_BORROW_WRITE};
use wang_core::{BufferHost, CheckedProject, Vm};

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

fn locations(program: &CheckedProject) -> Vec<String> {
    ownership::check(program)
        .into_iter()
        .filter(|d| d.code.as_deref() == Some(E_BORROW_WRITE))
        .map(|d| {
            let span = d.span.unwrap();
            d.file.unwrap().text[span.start as usize..span.end as usize].to_owned()
        })
        .collect()
}

#[test]
fn typed_field_and_index_writes_still_run_in_ordinary_mode() {
    let p = checked(
        r#"
class Cell { value:int32; }
fn field(x:Cell) { x.value += 5; }
fn index(xs:[int32]) { xs[0] = 8; }
fn main() {
    let cell = new Cell {value:1};
    let xs:[int32] = [1,2];
    field(cell);
    index(xs);
    Io.Println(cell.value);
    Io.Println(xs[0]);
}
"#,
    );
    assert_eq!(locations(&p), ["x.value", "xs[0]"]);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(p, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "6\n8\n");
}

#[test]
fn read_only_is_on_the_projected_storage_not_an_owned_wrapper() {
    let p = checked(
        r#"
class Cell { value:int32; }
class Wrapper { inner:Cell; other:int32; }
fn write(x:Cell) {
    let local = new Wrapper { inner:x, other:0 };
    local.other = 9;
    let field_alias = local.inner;
    field_alias.value = 7;
}
fn main() { write(new Cell {value:1}); }
"#,
    );
    assert_eq!(locations(&p), ["field_alias.value"]);
}

#[test]
fn readonly_joins_multiple_incoming_paths_but_fresh_rebind_clears_it() {
    let p = checked(
        r#"
class Cell { value:int32; }
fn partial(x:Cell, flag:bool) {
    var alias = x;
    if (flag) { alias = new Cell {value:1}; }
    alias.value = 3;
}
fn covered(x:Cell, flag:bool) {
    var alias = x;
    if (flag) {
        alias = new Cell {value:1};
    } else {
        alias = new Cell {value:2};
    }
    alias.value = 5;
}
fn main() {
    partial(new Cell {value:1}, true);
    covered(new Cell {value:1}, true);
}
"#,
    );
    let errors = ownership::check(&p);
    let errors: Vec<_> = errors
        .iter()
        .filter(|e| e.code.as_deref() == Some(E_BORROW_WRITE))
        .collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
    let span = errors[0].span.unwrap();
    assert_eq!(
        &errors[0].file.as_ref().unwrap().text[span.start as usize..span.end as usize],
        "alias.value"
    );
    assert!(
        span.start
            < errors[0]
                .file
                .as_ref()
                .unwrap()
                .text
                .find("fn covered")
                .unwrap() as u32
    );
}

#[test]
fn builtin_mutators_are_classified_by_resolved_kind_and_reachable_callees() {
    let p = checked(
        r#"
class Cell {
    value:int32;
    fn Set(v:int32) { self.value = v; }
}
fn user_method(c:Cell) { c.Set(8); }
fn bytes_helper(xs:bytes) {
    let sub = xs.View().Sub(0,2);
    sub.Set(0,99);
}
fn copy(xs:bytes) {
    let local = xs.Slice(0,2);
    local.Set(0,99);
}
fn list_helper(xs:List<int32>) { xs.Push(1); }
fn reborrow(xs:List<int32>) { list_helper(xs); }
fn unused(xs:bytes) { xs.Set(0,55); }
fn main() {
    let cell = new Cell {value:0};
    cell.Set(5);
    user_method(cell);
    let b = b"ab";
    bytes_helper(b);
    copy(b);
    let xs:List<int32> = List.New();
    reborrow(xs);
}
"#,
    );
    assert_eq!(locations(&p), ["sub", "xs"]);
}

#[test]
fn builtin_dependencies_with_mutators_do_not_add_new_errors_on_import() {
    let p = checked("import binary; fn main() {}");
    assert!(locations(&p).is_empty());
}
