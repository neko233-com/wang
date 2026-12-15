//! Only the same-class positive fixture reaches Vm. The other controls
//! compare checked declarations or standalone owner/alias witnesses.
use super::{key, Owners};
use crate::{driver::build_sources, value::Obj, BufferHost, CheckedProject, Value, Vm};
use std::{rc::Rc, sync::Arc};

const CELL: &str = "pub class Cell { readonly n: int; readonly ok: bool; }";
const BEFORE: &str = r#"import "model.wang" as m; import "other.wang" as o; import "helper.wang" as x;"#;
const AFTER: &str = r#"import "model.wang" as m; import "helper.wang" as x; import "other.wang" as o;"#;

fn checked(imports: &str, model: &str, next: bool) -> Arc<CheckedProject> {
    let value = if next { 99 } else { 7 };
    let watch = if next {
        // A cold load sees a dead witness. A hot load sees the retained
        // live observer first, before either strong slot has been migrated.
        "hot var watch: Weak<m.Cell> = Rc.New(new m.Cell { n: 5, ok: true }).Downgrade();"
    } else {
        "hot var watch: Weak<m.Cell> = local.Downgrade();"
    };
    let owners = format!(
        "hot var local: Rc<m.Cell> = Rc.New(new m.Cell {{ n: {value}, ok: true }}); \
         hot var alias: Rc<m.Cell> = local.Clone();"
    );
    let slots = if next { format!("{watch} {owners}") } else { format!("{owners} {watch}") };
    let source = format!(
        r#"{imports} {slots}
        hot var dead: Weak<m.Cell> = Rc.New(new m.Cell {{ n: 3, ok: false }}).Downgrade();
        fn main() {{
            Io.Println(local.Get().n);
            Io.Println(alias.Get().n);
            Io.Println(watch.StrongCount());
            Io.Println(dead.StrongCount());
        }}"#
    );
    build_sources(
        "main.wang",
        &[
            ("main.wang".into(), source),
            ("model.wang".into(), model.into()),
            ("other.wang".into(), CELL.into()),
            ("helper.wang".into(), "pub fn marker() -> int { return 1; }".into()),
        ],
    )
    .unwrap()
}

#[test]
fn same_owner_preserves_the_object_clones_and_weak_observers_in_either_order() {
    let old = checked(BEFORE, CELL, false);
    let next = checked(AFTER, CELL, true);
    assert_ne!(old.modules[2].path, next.modules[2].path);
    assert_eq!(next.globals_in_initialization_order().next().unwrap().name, "watch");
    let mut cold = Vm::new(BufferHost::new());
    cold.load(next.clone(), false).unwrap();
    assert_eq!(cold.run().unwrap(), 0);
    assert_eq!(cold.host().take_out(), "99\n99\n0\n0\n");

    let mut vm = Vm::new(BufferHost::new());
    vm.load(old, false).unwrap();
    let (outer, inner, expired) = {
        let globals = vm.globals();
        let Value::Rc(owner) = &globals["m0::local"] else { panic!() };
        let payload = owner.borrow();
        let Value::Obj(obj) = &*payload else { panic!() };
        let Value::WeakRc(expired) = &globals["m0::dead"] else { panic!() };
        (Rc::downgrade(owner), Rc::downgrade(obj), expired.clone())
    };
    vm.load(next, true).unwrap();
    let globals = vm.globals();
    for slot in ["m0::local", "m0::alias"] {
        let Value::Rc(owner) = &globals[slot] else { panic!() };
        assert!(outer.ptr_eq(&Rc::downgrade(owner)));
        let payload = owner.borrow();
        let Value::Obj(obj) = &*payload else { panic!() };
        assert!(inner.ptr_eq(&Rc::downgrade(obj)));
    }
    assert!(matches!(&globals["m0::watch"], Value::WeakRc(w) if w.ptr_eq(&outer)));
    assert!(matches!(&globals["m0::dead"], Value::WeakRc(w) if w.ptr_eq(&expired)));
    assert_eq!((outer.strong_count(), inner.strong_count(), expired.strong_count()), (2, 1, 0));
    assert_eq!(vm.reload_count, 1);
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "7\n7\n2\n0\n");
}

fn incompatible(a: &CheckedProject, b: &CheckedProject) {
    let schema = crate::hot_schema::preflight(a, b).unwrap();
    for slot in ["m0::local", "m0::watch"] {
        assert!(!schema.same_handle_type(a, b, &a.globals[slot].ty, &b.globals[slot].ty));
    }
}

#[test]
fn neither_a_moved_class_nor_a_reused_key_authorizes_the_old_object() {
    let old = checked(BEFORE, CELL, false);
    let moved = checked(
        r#"import "other.wang" as o; import "model.wang" as m; import "helper.wang" as x;"#,
        CELL,
        true,
    );
    let reused = checked(
        r#"import "other.wang" as m; import "model.wang" as o; import "helper.wang" as x;"#,
        CELL,
        true,
    );
    assert_ne!(old.globals["m0::local"].ty, moved.globals["m0::local"].ty);
    assert_eq!(old.globals["m0::local"].ty, reused.globals["m0::local"].ty);
    incompatible(&old, &moved);
    incompatible(&old, &reused);
}

#[test]
fn layout_field_permissions_and_unproved_graphs_require_cold_load() {
    let old = checked(BEFORE, CELL, false);
    for def in [
        "pub class Cell { readonly ok: bool; readonly n: int; }",
        "pub class Cell { readonly n: int32; readonly ok: bool; }",
        "pub class Cell { n: int; readonly ok: bool; }",
    ] {
        let next = checked(AFTER, def, true);
        incompatible(&old, &next);
    }
    for def in [
        "class Cell { n: int; }",
        "class Cell { readonly n: [int]; }",
        "class Item { readonly n: int; } class Cell { readonly item: Item; }",
    ] {
        let p = build_sources("main.wang", &[("main.wang".into(), def.into())]).unwrap();
        let schema = crate::hot_schema::preflight(&p, &p).unwrap();
        assert!(!schema.same_class(&p, &p, "m0::Cell"));
    }
}

#[test]
fn stable_field_ids_cannot_change_slots_even_if_the_types_match() {
    let model = |version, left, right| {
        let def = format!(
            r#"@WangSchema(id = "cell", version = {version})
            class Cell {{
                @WangField(id = {left}) readonly a: int;
                @WangField(id = {right}) readonly b: int;
            }}"#
        );
        build_sources("main.wang", &[("main.wang".into(), def)]).unwrap()
    };
    let p = model(1, 1, 2);
    let q = model(2, 2, 1);
    assert!(crate::hot_schema::preflight(&p, &p).unwrap().same_class(&p, &p, "m0::Cell"));
    let schema = crate::hot_schema::preflight(&p, &q).unwrap();
    assert!(!schema.same_class(&p, &q, "m0::Cell"));
}

#[test]
fn retained_root_index_is_non_owning_and_rejects_inner_aliases() {
    let p = checked(BEFORE, CELL, false);
    let ty = &p.globals["m0::local"].ty;
    let class = key(ty).unwrap();
    let make = || Value::rc(Value::obj(Obj {
        key: class.into(),
        name: "Cell".into(),
        fields: vec![("n".into(), Value::Int(7)), ("ok".into(), Value::Bool(true))],
    }));
    let root = make();
    let other = make();
    let Value::Rc(owner) = &root else { panic!() };
    let Value::Rc(unrelated) = &other else { panic!() };
    let live = Value::WeakRc(Rc::downgrade(owner));
    let mut owners = Owners::default();
    assert!(!owners.accepts(&p, class, &live));
    owners.note(ty, &root);
    assert!(owners.accepts(&p, class, &live));
    assert!(!owners.accepts(&p, class, &Value::WeakRc(Rc::downgrade(unrelated))));
    assert_eq!(Rc::strong_count(owner), 1);
    let alias = owner.borrow().clone();
    assert!(!owners.accepts(&p, class, &root));
    drop(alias);
    assert!(owners.accepts(&p, class, &root));
    let borrowed = owner.borrow_mut();
    assert!(!owners.accepts(&p, class, &root));
    drop(borrowed);
    drop(root);
    assert!(owners.accepts(&p, class, &live));
    assert!(matches!(live, Value::WeakRc(w) if w.strong_count() == 0));
}
