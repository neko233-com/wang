//! Ordinary in-memory hot reload of class-valued collection keys.
use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Vm};

fn check(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

const MAP_OLD: &str = r#"
class Key { area: int32; variant: int32; }
hot var scores: Map<Key, int32> = Map.New();
fn seed() {
    scores.Set(new Key { area: 1, variant: 7 }, 70);
    scores.Set(new Key { area: 1, variant: 9 }, 90);
}
fn main() {
    Io.Println(scores.Len());
    Io.Println(scores.Get(new Key { area: 1, variant: 7 }));
    Io.Println(scores.Get(new Key { area: 1, variant: 9 }));
}
"#;

const MAP_NEXT: &str = r#"
class Key { area: int32; }
hot var scores: Map<Key, int32> = Map.New();
fn main() {
    Io.Println(scores.Len());
    Io.Println(scores.Get(new Key { area: 1 }));
    Io.Println(scores.Get(new Key { area: 2 }));
}
"#;

const SET_OLD: &str = r#"
class Key { area: int32; variant: int32; }
hot var visited: Set<Key> = Set.New();
fn seed() {
    visited.Add(new Key { area: 1, variant: 7 });
    visited.Add(new Key { area: 1, variant: 9 });
}
fn main() {
    Io.Println(visited.Len());
    Io.Println(visited.Has(new Key { area: 1, variant: 7 }));
    Io.Println(visited.Has(new Key { area: 1, variant: 9 }));
}
"#;

const SET_NEXT: &str = r#"
class Key { area: int32; }
hot var visited: Set<Key> = Set.New();
fn main() {
    Io.Println(visited.Len());
    Io.Println(visited.Has(new Key { area: 1 }));
    Io.Println(visited.Has(new Key { area: 2 }));
}
"#;

fn trial(old: &str, next: &str, path: &str, output: &str) {
    let old_project = check(old);
    let next_project = check(next);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(old_project.clone(), false).unwrap();
    vm.run_function(old_project.entry, "seed", vec![]).unwrap();
    let errors = vm.load(next_project.clone(), true).unwrap_err();
    let [error] = errors.as_slice() else { panic!("{errors:?}") };
    assert_eq!(error.code.as_deref(), Some("E_HOT_SCHEMA_INCOMPATIBLE"));
    assert!(error.message.contains(path), "{errors:?}");
    assert!(error.message.contains("became equal to previously distinct"), "{errors:?}");
    assert!(Arc::ptr_eq(vm.project().unwrap(), &old_project));
    assert_eq!(vm.reload_count, 0);
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), output);

    // A removal remains legal if the retained fields still distinguish the keys.
    let disjoint_project = check(&old.replace("area: 1, variant: 9", "area: 2, variant: 9"));
    let mut vm = Vm::new(BufferHost::new());
    vm.load(disjoint_project.clone(), false).unwrap();
    vm.run_function(disjoint_project.entry, "seed", vec![]).unwrap();
    vm.load(next_project, true).unwrap();
    assert_eq!(vm.reload_count, 1);
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), output);
}

#[test]
fn hot_map_field_removal_refuses_unreachable_distinct_score() {
    trial(MAP_OLD, MAP_NEXT, "scores[1].<key>", "2\n70\n90\n");
}

#[test]
fn hot_set_field_removal_refuses_silent_membership_collapse() {
    trial(SET_OLD, SET_NEXT, "visited[1]", "2\ntrue\ntrue\n");
}
