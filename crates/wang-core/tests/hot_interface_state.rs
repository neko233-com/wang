//! Ordinary checked source, in-memory VM; no watcher, filesystem or host effects.
use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Vm};

const OLD: &str = r#"
interface Reader { fn sample(offset: int32) -> int32; }
class Aggro implements Reader {
    bias: int32;
    fn sample(offset: int32) -> int32 { return self.bias + offset; }
}
class Safe implements Reader {
    fn sample(offset: int32) -> int32 { return offset; }
}
hot var held: Aggro = new Aggro { bias: 11 };
hot var current: Reader = held;
fn main() {
    Io.Println(held.bias);
    held.bias += 2;
    Io.Println(current.sample(1));
}
"#;

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

fn checker_rejects_without_hot_load(vm: &Vm<BufferHost>, source: &str, installed: &Arc<CheckedProject>) {
    let errors = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
    assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_INTERFACE_IMPL_SIGNATURE")), "{errors:?}");
    assert!(Arc::ptr_eq(vm.project().unwrap(), installed));
    assert_eq!(vm.reload_count, 0);
}

fn reject(vm: &mut Vm<BufferHost>, next: &str, installed: &Arc<CheckedProject>, detail: &str) {
    let errors = vm.load(checked(next), true).unwrap_err();
    let [error] = errors.as_slice() else { panic!("{errors:?}") };
    assert_eq!(error.code.as_deref(), Some("E_HOT_SCHEMA_INCOMPATIBLE"), "{errors:?}");
    assert!(error.message.contains("current") && error.message.contains(detail), "{errors:?}");
    assert!(Arc::ptr_eq(vm.project().unwrap(), installed));
    assert_eq!(vm.reload_count, 0);
}

#[test]
fn local_hot_interface_keeps_concrete_alias_and_refuses_changed_contract_or_live_implementation() {
    let old = checked(OLD);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(old.clone(), false).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "11\n14\n");

    reject(&mut vm, &OLD.replace("sample", "read"), &old, "hot interface contract changed");
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "13\n16\n");

    let lost = OLD.replace("class Aggro implements Reader", "class Aggro")
        .replace("current: Reader = held", "current: Reader = new Safe {}");
    reject(&mut vm, &lost, &old, "live class no longer has a paired local implementation");
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "15\n18\n");

    // An erased concrete result now fails during ordinary checking, before
    // it can replace the installed project (even with Safe as the default).
    let wildcard = OLD.replace(
        "fn sample(offset: int32) -> int32 { return self.bias + offset; }",
        "fn sample(offset: int32) -> any { return offset; }",
    ).replace("current: Reader = held", "current: Reader = new Safe {}");
    checker_rejects_without_hot_load(&vm, &wildcard, &old);
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "17\n20\n");

    // Resolve the interface first during migration, then the concrete
    // alias. Candidate's independent cold defaults must not replace them.
    let declarations = "hot var held: Aggro = new Aggro { bias: 11 };\nhot var current: Reader = held;";
    assert!(OLD.contains(declarations));
    let next = OLD.replace(
        declarations,
        "hot var current: Reader = new Safe {};\nhot var held: Aggro = new Aggro { bias: 100 };",
    ).replace("self.bias + offset", "self.bias * 2 + offset");
    let next = checked(&next);
    vm.load(next.clone(), true).unwrap();
    assert_eq!(vm.reload_count, 1);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &next));
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "19\n43\n");
}

#[test]
fn direct_hot_interface_array_preserves_repeated_concrete_alias_and_rejects_bad_dispatch() {
    let old_source = OLD.replace("hot var current: Reader = held;", "hot var actors: [Reader] = [held, held];")
        .replace("Io.Println(current.sample(1));", r#"
            let first: Reader = actors[0];
            let second: Reader = actors[1];
            Io.Println(first.sample(1));
            Io.Println(second.sample(2));
        "#);
    let prior = checked(&old_source);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(prior.clone(), false).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "11\n14\n15\n");

    let declarations = "hot var held: Aggro = new Aggro { bias: 11 };\nhot var actors: [Reader] = [held, held];";
    assert!(old_source.contains(declarations));
    let next_source = old_source.replace(declarations,
        "hot var actors: [Reader] = [new Safe {}, new Safe {}];\nhot var held: Aggro = new Aggro { bias: 100 };");
    let wildcard = next_source.replace(
        "fn sample(offset: int32) -> int32 { return self.bias + offset; }",
        "fn sample(offset: int32) -> any { return offset; }",
    );
    checker_rejects_without_hot_load(&vm, &wildcard, &prior);

    // This candidate does check: its cold array uses only Safe. Hot
    // migration must reject the previously retained Aggro at actors[0].
    let lost = next_source.replace("class Aggro implements Reader", "class Aggro");
    let errors = vm.load(checked(&lost), true).unwrap_err();
    let [error] = errors.as_slice() else { panic!("{errors:?}") };
    assert_eq!(error.code.as_deref(), Some("E_HOT_SCHEMA_INCOMPATIBLE"));
    assert!(error.message.contains("actors[0]") && error.message.contains("paired local implementation"), "{errors:?}");
    assert!(Arc::ptr_eq(vm.project().unwrap(), &prior));
    assert_eq!(vm.reload_count, 0);
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "13\n16\n17\n");

    let next = checked(&next_source.replace("self.bias + offset", "self.bias * 2 + offset"));
    vm.load(next.clone(), true).unwrap();
    assert!(Arc::ptr_eq(vm.project().unwrap(), &next));
    assert_eq!(vm.reload_count, 1);
    // Mutate the concrete global after the interface-first migration. Both
    // formerly repeated array elements must see that exact new object.
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "15\n35\n36\n");
}


#[test]
fn direct_array_copy_cannot_authorize_nested_or_readonly_interface_alias() {
    use std::rc::Rc;
    use wang_core::Value;

    let ingredients = OLD.replace("hot var current: Reader = held;",
        "hot var actors: [Reader] = [held];\n__ALIAS__")
        .replace("Io.Println(current.sample(1));", "let actor: Reader = __READ__;\n    Io.Println(actor.sample(1));");
    for (alias, read, slot, path) in [
        ("class Group { actors: [Reader]; }\nhot var backup: Group = new Group { actors: actors };",
            "backup.actors[0]", "backup", "backup.actors[0]"),
        ("hot var view: ReadOnlyList<Reader> = actors;",
            "view[0]", "view", "view[0]"),
    ] {
        let source = ingredients.replace("__ALIAS__", alias).replace("__READ__", read);
        let prior = checked(&source);
        let module = prior.entry;
        let mut vm = Vm::new(BufferHost::new());
        vm.load(prior.clone(), false).unwrap();
        let Value::Array(owner) = vm.globals()[&format!("m{module}::actors")].clone() else {
            panic!("expected original array");
        };
        let alias = vm.globals()[&format!("m{module}::{slot}")].clone();
        let alias = match alias {
            Value::Obj(group) => group.borrow().get("actors").unwrap().clone(),
            other => other,
        };
        let Value::Array(alias) = alias else { panic!("expected original array alias") };
        assert!(Rc::ptr_eq(&owner, &alias));
        vm.run().unwrap();
        assert_eq!(vm.host().take_out(), "11\n14\n");

        let candidate = checked(&source.replace("self.bias + offset", "self.bias * 2 + offset"));
        let errors = vm.load(candidate, true).unwrap_err();
        let [error] = errors.as_slice() else { panic!("{errors:?}") };
        assert_eq!(error.code.as_deref(), Some("E_HOT_SCHEMA_INCOMPATIBLE"));
        assert!(error.message.contains(path) && error.message.contains("requires a directly declared hot array"), "{errors:?}");
        assert!(Arc::ptr_eq(vm.project().unwrap(), &prior));
        assert_eq!(vm.reload_count, 0);
        vm.run().unwrap();
        assert_eq!(vm.host().take_out(), "13\n16\n");
    }

    // Empty values have no live implementation to prove; the legacy
    // Array/ReadOnlyList storage alias remains valid for unrelated reloads.
    let empty = OLD.replace(
        "hot var current: Reader = held;",
        "hot var actors: [Reader] = [];\nhot var view: ReadOnlyList<Reader> = actors;",
    ).replace("Io.Println(current.sample(1));", "Io.Println(view.Len());");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(&empty), false).unwrap();
    vm.load(checked(&empty.replace("self.bias + offset", "self.bias * 2 + offset")), true).unwrap();
    assert_eq!(vm.reload_count, 1);
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "11\n0\n");
}
