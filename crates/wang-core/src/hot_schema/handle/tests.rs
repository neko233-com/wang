//! Only the same-owner, same-codebook case is loaded by a VM. All rejection
//! controls compare independently valid checked declarations without values.
use std::{rc::Rc, sync::Arc};

use crate::{driver::build_sources, BufferHost, CheckedProject, Value, Vm};

const FIRST: &str = r#"import "left.wang" as a; import "right.wang" as b;"#;
const SECOND: &str = r#"import "right.wang" as b; import "left.wang" as a;"#;
const PHASE: &str = "Idle = 3, Ready = 7";
const SLOTS: [&str; 5] = ["local", "shared", "watch_local", "watch_shared", "expired"];

fn checked(imports: &str, owner: &str, left: &str, member: &str) -> Arc<CheckedProject> {
    let source = format!(
        r#"
        {imports}
        hot var local: Rc<{owner}.Phase> = Rc.New({owner}.Phase.{member});
        hot var shared: Arc<{owner}.Phase> = Arc.New({owner}.Phase.{member});
        hot var watch_local: Weak<{owner}.Phase> = local.Downgrade();
        hot var watch_shared: Weak<{owner}.Phase> = shared.Downgrade();
        hot var expired: Weak<{owner}.Phase> = Rc.New({owner}.Phase.{member}).Downgrade();
        fn main() {{
            Io.Println(local.Get());
            Io.Println(shared.Get());
        }}
    "#
    );
    build_sources(
        "main.wang",
        &[
            ("main.wang".into(), source),
            ("left.wang".into(), format!("pub enum Phase {{ {left} }}")),
            ("right.wang".into(), format!("pub enum Phase {{ {PHASE} }}")),
        ],
    )
    .unwrap()
}

#[test]
fn reordered_owner_retains_allocations_and_live_and_expired_observers() {
    let old = checked(FIRST, "a", PHASE, "Ready");
    let next = checked(SECOND, "a", "Ready = 7, Idle = 3", "Idle");
    for slot in SLOTS {
        let key = format!("m0::{slot}");
        assert_ne!(old.globals[&key].ty, next.globals[&key].ty);
    }
    let mut vm = Vm::new(BufferHost::new());
    vm.load(old, false).unwrap();
    // Save only weak witnesses. A replaced owner cannot be kept alive here.
    let before = vm.globals();
    let Value::Rc(local) = &before["m0::local"] else {
        panic!("expected local owner");
    };
    let Value::Arc(shared) = &before["m0::shared"] else {
        panic!("expected shared owner");
    };
    let Value::WeakRc(expired) = before["m0::expired"].clone() else {
        panic!("expected local observer");
    };
    let local = Rc::downgrade(local);
    let shared = Arc::downgrade(shared);
    assert_eq!(expired.strong_count(), 0);

    vm.load(next, true).unwrap();
    let after = vm.globals();
    assert!(matches!(&after["m0::local"], Value::Rc(v) if Rc::downgrade(v).ptr_eq(&local)));
    assert!(matches!(&after["m0::shared"], Value::Arc(v) if Arc::downgrade(v).ptr_eq(&shared)));
    assert!(matches!(&after["m0::watch_local"], Value::WeakRc(v) if v.ptr_eq(&local)));
    assert!(matches!(&after["m0::watch_shared"], Value::WeakArc(v) if v.ptr_eq(&shared)));
    assert!(matches!(&after["m0::expired"], Value::WeakRc(v) if v.ptr_eq(&expired)));
    assert_eq!(local.strong_count(), 1);
    assert_eq!(shared.strong_count(), 1);
    assert_eq!(expired.strong_count(), 0);
    assert_eq!(vm.reload_count, 1);
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "7\n7\n");
}

fn rejects_same_keys(old: &CheckedProject, new: &CheckedProject) {
    let schema = crate::hot_schema::preflight(old, new).unwrap();
    for slot in SLOTS {
        let key = format!("m0::{slot}");
        let a = &old.globals[&key].ty;
        let b = &new.globals[&key].ty;
        assert_eq!(a, b, "this control requires identical graph-local keys");
        assert!(!schema.same_handle_type(old, new, a, b), "{slot}");
    }
}

#[test]
fn checked_owner_matters_even_when_keys_and_all_codes_match() {
    let old = checked(FIRST, "a", PHASE, "Ready");
    let other = checked(SECOND, "b", PHASE, "Ready");
    rejects_same_keys(&old, &other);
}

#[test]
fn every_checked_member_must_keep_its_name_and_code() {
    let old = checked(FIRST, "a", PHASE, "Ready");
    for changed in [
        "Idle = 4, Ready = 7",
        "Paused = 3, Ready = 7",
        "Ready = 7",
        "Idle = 3, Ready = 7, Active = 11",
        "Idle = 7, Ready = 3",
    ] {
        let next = checked(FIRST, "a", changed, "Ready");
        rejects_same_keys(&old, &next);
    }
}

#[test]
fn owner_kinds_stay_distinct_for_the_same_checked_enum() {
    let old = checked(FIRST, "a", PHASE, "Ready");
    let new = checked(SECOND, "a", PHASE, "Ready");
    let schema = crate::hot_schema::preflight(&old, &new).unwrap();
    for from in ["m0::local", "m0::shared", "m0::watch_local"] {
        for to in ["m0::local", "m0::shared", "m0::watch_local"] {
            assert_eq!(
                schema.same_handle_type(&old, &new, &old.globals[from].ty, &new.globals[to].ty),
                from == to
            );
        }
    }
}
