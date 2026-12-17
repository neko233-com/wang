//! In-memory VM swaps. Never run a rejected program or a file watcher.
use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Vm};

const ORIGINAL: &str = r#"
    class Room { hp: int; }
    hot var room: Room = new Room { hp: 37 };
    fn main() { Io.Println(room.hp); }
"#;

fn checked(text: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap()
}

fn reject(vm: &mut Vm<BufferHost>, candidate: Arc<CheckedProject>, expected: &str) {
    let prior = vm.project().unwrap().clone();
    let count = vm.reload_count;
    let errors = vm.load(candidate, true).unwrap_err();
    assert_eq!(errors[0].code.as_deref(), Some("E_HOT_SCHEMA_INCOMPATIBLE"));
    assert!(errors[0].message.contains("room.phase"), "{errors:?}");
    assert!(Arc::ptr_eq(vm.project().unwrap(), &prior));
    assert_eq!(vm.reload_count, count);
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), expected);
}

#[test]
fn nested_member_defaults_preserve_aliases_and_are_not_reapplied() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(
        checked(
            r#"
        class Room { hp: int; }
        hot var a: Room = new Room { hp: 17 };
        hot var b: Room = a;
        hot var c: Room = new Room { hp: 19 };
        fn main() {}
    "#,
        ),
        false,
    )
    .unwrap();
    let next = r#"
        enum Phase { Idle = 3, Ready = 7, Active = 29 }
        class Session { @Default(member = "Ready") phase: Phase; }
        class Room { hp: int; session: Session; }
        fn make() -> Room {
            return new Room { hp: 0, session: new Session { phase: Phase.Idle } };
        }
        hot var a: Room = make();
        hot var b: Room = make();
        hot var c: Room = make();
        fn main() {
            Io.Println(a.hp);
            Io.Println(a.session.phase);
            a.session.phase = Phase.Active;
            Io.Println(b.session.phase);
            Io.Println(c.session.phase);
        }
    "#;
    vm.load(checked(next), true).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "17\n7\n29\n7\n");
    vm.load(checked(&next.replace("\"Ready\"", "\"Idle\"")), true)
        .unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "17\n29\n29\n7\n");
    assert_eq!(vm.reload_count, 2);
}

#[test]
fn exact_module_selects_the_default_and_retains_its_active_member_across_swaps() {
    let project = |imports: &str, owner: &str, member: &str, left: &str, right: &str| {
        let entry = format!(
            r#"
            {imports}
            class Room {{ hp: int; @Default(member = {member}) phase: {owner}.Phase; }}
            hot var room: Room = new Room {{ hp: 0, phase: {owner}.Phase.Idle }};
            fn main() {{ Io.Println(room.hp); Io.Println(room.phase); }}
        "#
        );
        build_sources(
            "main.wang",
            &[
                ("main.wang".into(), entry),
                (
                    "left.wang".into(),
                    format!("pub enum Phase {{ Idle = 3, {left} }}"),
                ),
                (
                    "right.wang".into(),
                    format!("pub enum Phase {{ Idle = 3, {right} }}"),
                ),
            ],
        )
        .unwrap()
    };
    let first = r#"import "left.wang" as a; import "right.wang" as b;"#;
    let second = r#"import "right.wang" as b; import "left.wang" as a;"#;
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(ORIGINAL), false).unwrap();
    // A homonym in another module must not supply a missing member.
    reject(
        &mut vm,
        project(first, "b", "Ready", "Ready = 7", "Other = 43"),
        "37\n",
    );
    vm.load(
        project(first, "b", "Ready", "Ready = 7", "Ready = 43"),
        true,
    )
    .unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "37\n43\n");
    // Even a valid Idle default must never replace the live Ready value.
    for (owner, right) in [
        ("a", "Ready = 43"),
        ("b", "Recycled = 43"),
        ("b", "Ready = 44"),
    ] {
        reject(
            &mut vm,
            project(second, owner, "Idle", "Ready = 43", right),
            "37\n43\n",
        );
    }
    vm.load(
        project(second, "b", "Idle", "Ready = 7", "Ready = 43"),
        true,
    )
    .unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "37\n43\n");
    assert_eq!(vm.reload_count, 2);
}

#[test]
fn invalid_new_defaults_leave_the_old_program_available_for_retry() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(ORIGINAL), false).unwrap();
    let candidate = |anno: &str, ty: &str, init: &str| {
        checked(&format!(
            r#"
        enum Phase {{ Idle = 0, Ready = 7 }}
        class Room {{ hp: int; {anno} phase: {ty}; }}
        hot var room: Room = new Room {{ hp: 0, phase: {init} }};
        fn main() {{ Io.Println(room.hp); Io.Println(room.phase); }}
    "#
        ))
    };
    for annotation in [
        "",
        "@Default(7)",
        r#"@Default("Ready")"#,
        r#"@Default(value = "Ready")"#,
        r#"@Default(member = "ready")"#,
        r#"@Default(member = "Phase.Ready")"#,
        "@Default(member = 7)",
        "@Default(member = Ready, member = Ready)",
        "@Default(member = Ready) @Default(member = Idle)",
    ] {
        reject(
            &mut vm,
            candidate(annotation, "Phase", "Phase.Idle"),
            "37\n",
        );
    }
    reject(
        &mut vm,
        candidate("@Default(member = Ready)", "int", "0"),
        "37\n",
    );
    vm.load(
        candidate("@Default(member = Ready)", "Phase", "Phase.Idle"),
        true,
    )
    .unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "37\n7\n");
    assert_eq!(vm.reload_count, 1);
}
