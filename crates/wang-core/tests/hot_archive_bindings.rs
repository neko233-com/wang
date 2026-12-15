//! Source projects and cold images, no watcher or child processes.
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

use wang_core::{
    driver::{build, build_sources_with_links},
    wanglib::{encode_for, open_bytes},
    BufferHost, CheckedProject, Vm,
};

const INITIAL: &str = "import red as a; import blue as b; fn main() { a.tick(); b.tick(); }";
const REVERSED: &str =
    "import blue as north; import red as south; fn main() { south.tick(); north.tick(); }";
const MARKER: &str = r#"
fn initialize() -> int { Io.Println("candidate"); return 0; }
var marker: int = initialize();
"#;

struct Sources(PathBuf);

impl Drop for Sources {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn archive(main: &str, marked: bool, extra: &str) -> Arc<CheckedProject> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "wang-hot-bindings-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    let src = Sources(dir);
    let write = |file: &str, contents: &str| {
        let path = src.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    };
    write(
        "app/wang.toml",
        r#"[package]
name = "binding-app"
entry = "main.wang"
[dependencies]
red = { path = "../red" }
blue = { path = "../blue" }
second_red = { path = "../red" }
"#,
    );
    write("app/main.wang", main);
    write(
        "app/deps/pkg0/main.wang",
        "hot var n: int = 400; pub fn tick() { n += 1; Io.Println(n); }",
    );
    for (name, n, phase) in [("red", 10, 7), ("blue", 80, 9)] {
        write(
            &format!("{name}/wang.toml"),
            &format!("[package]\nname = \"{name}\"\nentry = \"main.wang\"\n"),
        );
        write(
            &format!("{name}/main.wang"),
            &format!(
                r#"import "state.wang" as data;
hot var n: int = {n};
pub fn tick() {{ n += 1; Io.Println(n); data.show(); }}"#
            ),
        );
        let mut state = if marked {
            format!(
                r#"@WangSchema(id = "count.{name}", version = 1)
class Score {{ @WangField(id = 1) points: int; }}
enum Phase {{ Ready = {phase} }}
hot var score: Score = new Score {{ points: {n} }};
hot var step: Phase = Phase.Ready;
pub fn show() {{ score.points += 2; Io.Println(score.points); Io.Println(step); }}"#
            )
        } else {
            "pub fn show() {}".to_owned()
        };
        if name == "red" {
            state.push_str(extra);
        }
        write(&format!("{name}/state.wang"), &state);
    }
    let bytes = encode_for(&build(&src.0.join("app")).unwrap(), "server").unwrap();
    let removed = src.0.clone();
    drop(src);
    assert!(!removed.try_exists().unwrap());
    open_bytes(&bytes).unwrap().program
}

fn output(vm: &mut Vm<BufferHost>, expected: &str) {
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), expected);
}

fn refused(vm: &mut Vm<BufferHost>, bad: Arc<CheckedProject>) {
    let old = vm.project().unwrap().clone();
    let count = vm.reload_count;
    let errors = vm.load(bad, true).unwrap_err();
    assert_eq!(errors[0].code.as_deref(), Some("E_HOT_SCHEMA_INCOMPATIBLE"));
    assert!(errors[0].message.contains("package relocation"), "{errors:?}");
    assert!(vm.host().take_out().is_empty());
    assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
    assert_eq!(vm.reload_count, count);
}

#[test]
fn reversed_direct_packages_keep_globals_fields_and_enum_owners() {
    let old = archive(INITIAL, true, "");
    let new = archive(REVERSED, true, "");
    let path = |p: &CheckedProject, alias: &str| {
        p.modules[p.modules[p.entry].aliases[alias]].path.clone()
    };
    assert_eq!(path(&old, "a"), "deps/pkg0/main.wang");
    assert_eq!(path(&new, "north"), "deps/pkg0/main.wang");
    assert_eq!(path(&new, "south"), "deps/pkg1/main.wang");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(old, false).unwrap();
    output(&mut vm, "11\n12\n7\n81\n82\n9\n");
    vm.load(new, true).unwrap();
    output(&mut vm, "12\n14\n7\n82\n84\n9\n");
    assert_eq!(vm.reload_count, 1);
}

#[test]
fn edited_helper_or_extra_root_binding_refuses_then_exact_retry_commits() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(archive(INITIAL, false, ""), false).unwrap();
    output(&mut vm, "11\n81\n");
    let changed = format!("{REVERSED}\n{MARKER}");
    refused(&mut vm, archive(&changed, false, "\n// edit"));
    output(&mut vm, "12\n82\n");
    let shared = format!("import blue; import red; import second_red;\n{MARKER}\nfn main() {{}}");
    refused(&mut vm, archive(&shared, false, ""));
    output(&mut vm, "13\n83\n");
    vm.load(archive(REVERSED, false, ""), true).unwrap();
    output(&mut vm, "14\n84\n");
    assert_eq!(vm.reload_count, 1);
}

#[test]
fn genuine_local_file_can_displace_a_package_and_then_edit_in_place() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(archive(INITIAL, false, ""), false).unwrap();
    output(&mut vm, "11\n81\n");
    let main = r#"import red as a; import blue as b; import "deps/pkg0/main.wang" as own;
fn main() { a.tick(); b.tick(); own.tick(); }"#;
    vm.load(archive(main, false, ""), true).unwrap();
    output(&mut vm, "12\n82\n401\n");
    vm.load(archive(main, false, "\n// same owner and slot"), true)
        .unwrap();
    output(&mut vm, "13\n83\n402\n");
}

#[test]
fn overwritten_local_alias_cannot_authorize_even_a_single_file_move() {
    // Virtual bundles historically retain the last local alias, unlike the
    // physical loader. A surviving link must not erase a collision.
    let project = |slot: &str, imports: &str| {
        build_sources_with_links(
            "main.wang",
            &[
                ("main.wang".into(), format!("{imports} fn main() {{ p.tick(); }}")),
                ("extra.wang".into(), "fn spare() {}".into()),
                (
                    slot.into(),
                    "hot var n: int = 3; pub fn tick() { n += 1; Io.Println(n); }".into(),
                ),
            ],
            &[(("main.wang".to_owned(), "red".to_owned()), slot.into())].into(),
        )
        .unwrap()
    };
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project("deps/pkg0/main.wang", "import red as p;"), false)
        .unwrap();
    output(&mut vm, "4\n");
    let imports = r#"import "extra.wang" as p; import red as p;"#;
    refused(&mut vm, project("deps/pkg1/main.wang", imports));
    output(&mut vm, "5\n");
}

#[test]
fn indirect_binding_with_the_same_synthetic_importer_path_is_not_a_proof() {
    let project = |first: &str, second: &str, left: i32, right: i32| {
        let head = "main.wang";
        let branch = "import common; pub fn tick() { common.tick(); }";
        let leaf = |n| format!("hot var n: int = {n}; pub fn tick() {{ n += 1; Io.Println(n); }}");
        let a = "deps/pkg0/main.wang";
        let x = "deps/pkg1/main.wang";
        let b = "deps/pkg2/main.wang";
        let y = "deps/pkg3/main.wang";
        let main =
            format!("import {first}; import {second}; fn main() {{ red.tick(); blue.tick(); }}");
        build_sources_with_links(
            head,
            &[
                (head.into(), main),
                (a.into(), branch.into()),
                (x.into(), leaf(left)),
                (b.into(), branch.into()),
                (y.into(), leaf(right)),
            ],
            &[
                ((head.into(), first.into()), a.into()),
                ((head.into(), second.into()), b.into()),
                ((a.into(), "common".into()), x.into()),
                ((b.into(), "common".into()), y.into()),
            ]
            .into(),
        )
        .unwrap()
    };
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project("red", "blue", 10, 80), false).unwrap();
    output(&mut vm, "11\n81\n");
    refused(&mut vm, project("blue", "red", 80, 10));
    output(&mut vm, "12\n82\n");
}
