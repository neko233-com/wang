use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use wang_core::driver::{build, build_sources};
use wang_core::host::BufferHost;
use wang_core::{wanglib, Vm};

fn run_source(source: &str) -> (i32, String) {
    let files = vec![("main.wang".to_string(), source.to_string())];
    let program = build_sources("main.wang", &files).expect("type check failed");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).expect("load failed");
    let code = vm.run().expect("run failed");
    (code, vm.host().take_out())
}

#[test]
fn async_await_evaluates_in_order() {
    let source = r#"
async fn add(a: i32, b: i32) -> i32 {
    return a + b;
}

async fn main() {
    let value = await add(20, 22);
    io.println("value={value}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "value=42\n");
}

#[test]
fn await_outside_async_is_rejected() {
    let files = vec![(
        "main.wang".to_string(),
        "fn main() { let x = await 1; }\n".to_string(),
    )];
    let error = build_sources("main.wang", &files).expect_err("await should be rejected");
    assert!(error
        .iter()
        .any(|diagnostic| diagnostic.message.contains("inside an `async fn`")));
}

#[test]
fn wanglib_roundtrip_runs_the_archive() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("wang-lib-test-{stamp}"));
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("main.wang");
    fs::write(
        &source,
        "hot var generation: i32 = 7;\nfn main() { io.println(\"gen={generation}\"); }\n",
    )
    .unwrap();

    let build = build(&source).expect("build failed");
    let archive = dir.join("app.wanglib");
    let written = wanglib::pack(&build, Some(&archive)).expect("pack failed");
    assert_eq!(written, archive);

    let package = wanglib::open(&archive).expect("open failed");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(package.program, false).expect("load failed");
    assert_eq!(vm.run().expect("run failed"), 0);
    assert_eq!(vm.host().take_out(), "gen=7\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wanglib_survives_a_multi_file_project() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("wang-lib-multi-{stamp}"));
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("wang.toml"),
        "[package]\nname = \"multi\"\nversion = \"0.1.0\"\nentry = \"src/main.wang\"\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/main.wang"),
        "import \"room.wang\" as room;\nfn main() { io.println(room.label()); }\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/room.wang"),
        "pub fn label() -> string { return \"room-42\"; }\n",
    )
    .unwrap();

    let build = build(&dir).expect("build failed");
    let archive = dir.join("multi.wanglib");
    wanglib::pack(&build, Some(&archive)).expect("pack failed");
    let package = wanglib::open(&archive).expect("open failed");
    assert_eq!(package.program.modules.len(), 2);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(package.program, false).expect("load failed");
    assert_eq!(vm.run().expect("run failed"), 0);
    assert_eq!(vm.host().take_out(), "room-42\n");
    let _ = fs::remove_dir_all(&dir);
}
