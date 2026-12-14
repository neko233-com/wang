//! Real generated Wang tests, linked only by the bounded private harness.
use super::{coff, embedded_asset, WindowsSubsystem, RUNTIME_X64_WIN_PREFIX};
use crate::{select_tests, tests::in_memory_build, AotCompiler};
use std::path::PathBuf;

const PACKET: [&str; 2] = ["wang_task_packet_new_v1", "wang_task_consume_v1"];

fn has(code: &[u8], symbol: &str) -> bool {
    let name = format!("{symbol}\0");
    code.windows(name.len()).any(|s| s == name.as_bytes())
}

fn generate(source: &str, enabled: bool) -> Vec<u8> {
    let build = in_memory_build(source);
    let entries = select_tests(&build.program, None).unwrap();
    assert_eq!(entries.len(), 1);
    let compiler = if enabled {
        AotCompiler::configured(&build, false, None, entries, false, true)
    } else {
        AotCompiler::new(&build, false, None, entries, false)
    }.unwrap();
    let (bytes, thunks, _) = compiler.compile().unwrap();
    assert!(thunks.is_empty());
    assert!(has(&bytes, "wang_task_drain"));
    bytes
}

#[test]
fn packet_codegen_keeps_default_unbound_and_outside_calls_raw() {
    let source = r#"
        fn worker(a: Arc<int64>) { Io.Println(a.Get()); }
        fn fresh() -> Arc<int64> { return Arc.New(11); }
        @test fn a_case() {
            let saved: Arc<int64> = Arc.New(7);
            let first = Task.Launch(worker, saved);
            Assert(first.Join());
        }
    "#;
    let build = in_memory_build(source);
    let entries = select_tests(&build.program, None).unwrap();
    assert!(AotCompiler::configured(&build, false, None, Vec::new(), false, true).is_err());
    assert!(AotCompiler::configured(&build, true, None, entries, false, true).is_err());
    let normal = generate(source, false);
    let opted = generate(source, true);
    assert!(has(&normal, "wang_task_spawn") && !has(&opted, "wang_task_spawn"));
    for name in PACKET {
        assert!(!has(&normal, name) && has(&opted, name));
    }
    for unsupported in ["Task.Launch(worker, fresh())", "Task.Launch(worker, saved.Clone())",
                        "Task.LaunchWith(Cancel.Token(), worker, saved)", "Task.LaunchScoped(worker, saved)"] {
        let raw = generate(&source.replace("Task.Launch(worker, saved)", unsupported), true);
        assert!(PACKET.iter().all(|name| !has(&raw, name)), "{unsupported}");
    }
}

#[test]
#[ignore = "scripts/verify-windows-invocation-packets.ps1 owns the private objects and jobs"]
fn self_link_invocation_packets() {
    let allowed = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../build/invocation-packets").canonicalize().unwrap();
    let dir = PathBuf::from(std::env::var_os("WANG_PACKET_TEST_DIR").unwrap()).canonicalize().unwrap();
    assert_eq!(dir.parent(), Some(allowed.as_path()));
    let probe = std::fs::read(dir.join("probe.obj")).unwrap();
    let types = std::fs::read(dir.join("types.obj")).unwrap();
    let stack = std::fs::read(dir.join("stack.obj")).unwrap();

    let work = r#"
        fn worker(a: Arc<int64>, b: Arc<int64>, left: int64, right: int64) {
            Io.Println(a.Get());
            Io.Println(b.Get());
            Io.Println(left);
            Io.Println(right);
        }
        fn fail_operand() -> int64 {
            Panic("capture primary");
            return 0;
        }
        fn later() -> int64 {
            Io.Println("forbidden operand");
            return 0;
        }
    "#;
    let init = format!("{work}{}", r#"
        let early: Task = Task.Launch(worker, Arc.New(7 as int64), Arc.New(8 as int64), fail_operand(), later());
        let late: int64 = later();
        @test fn a_case() { Io.Println("forbidden body"); }
    "#);
    let partial = format!("{work}{}", r#"
        @test fn a_case() {
            let saved: Arc<int64> = Arc.New(7);
            let job = Task.Launch(worker, saved, Arc.New(fail_operand()), later(), later());
            Io.Println("forbidden tail");
        }
    "#);
    let body = format!("{work}{}", r#"
        @test fn a_case() {
            let saved: Arc<int64> = Arc.New(7);
            let baseline = saved.StrongCount();
            let job = Task.Launch(worker, saved, Arc.New(8 as int64), 9 as int64, 10 as int64);
            let alias = job;
            if job.Join() {
                Assert(alias.IsCompleted() && !alias.IsFailed() && !alias.IsCancelled());
                Io.Println("joined");
            } else {
                Assert(!alias.Join() && !alias.IsCompleted());
                if alias.IsFailed() {
                    Assert(!job.IsCancelled());
                    Io.Println("failed receipt");
                } else {
                    Assert(alias.IsCancelled());
                    Io.Println("cancelled");
                }
            }
            Assert(job.IsDone() && !alias.Cancel());
            Assert(saved.StrongCount() == baseline && saved.Get() == 7);
        }
    "#);
    // The same worker is first raw, then owned; another worker tests the
    // reverse order in the very same image. No cache hit may cross modes.
    let mixed = r#"
        fn first(n: int64, owner: Arc<int64>) { Io.Println(n); }
        fn second(n: int64, owner: Arc<int64>) { Io.Println(owner.Get()); }
        @test fn a_case() {
            let saved: Arc<int64> = Arc.New(7);
            let before = saved.StrongCount();
            let narrow: int32 = -3;
            let wide: int64 = 9;
            let a = Task.Launch(first, narrow, saved);
            Assert(a.Join() && saved.StrongCount() == before);
            let b = Task.Launch(first, wide, saved);
            Assert(b.Join() && saved.StrongCount() == before);
            let c = Task.Launch(second, wide, saved);
            Assert(c.Join() && saved.StrongCount() == before);
            let d = Task.Launch(second, narrow, saved);
            Assert(d.Join() && saved.StrongCount() == before);
        }
    "#;
    let overlap = r#"
        fn leaf(n: int64) {}
        @test fn a_case() {
            let first = Task.Launch(leaf, 17 as int64);
            let second = Task.Launch(leaf, 29 as int64);
        }
    "#;
    let empty = r#"
        fn leaf() { Io.Println("zero"); }
        @test fn a_case() {
            let job = Task.Launch(leaf);
            Assert(job.Join());
        }
    "#;
    for (name, source) in [("init", init.as_str()), ("partial", partial.as_str()),
                           ("body", body.as_str()), ("mixed", mixed), ("overlap", overlap), ("empty", empty)] {
        let code = generate(source, true);
        let normal = generate(source, false);
        for symbol in PACKET {
            assert!(has(&code, symbol) && !has(&normal, symbol), "{name}: {symbol}");
        }
        assert_eq!(has(&code, "wang_task_spawn"), name == "mixed", "{name}");
        if name == "empty" {
            // A default object set must refuse a consuming packet, not
            // silently bind its ordinary (ptr) entry or create a partial PE.
            let old = embedded_asset(RUNTIME_X64_WIN_PREFIX).unwrap();
            coff::link_pe32plus(&[&normal, old, &types, &stack],
                &dir.join("raw-control.exe"), WindowsSubsystem::Console).unwrap();
            let path = dir.join("incompatible.exe");
            let reason = coff::link_pe32plus(&[&code, old, &types, &stack], &path,
                WindowsSubsystem::Console).err().unwrap().to_string();
            assert!(PACKET.iter().any(|sym| reason.contains(*sym)), "{reason}");
            assert!(!path.exists());
        }
        std::fs::write(dir.join(format!("{name}.obj")), &code).unwrap();
        coff::link_pe32plus(&[&code, &probe, &types, &stack],
            &dir.join(format!("{name}.exe")), WindowsSubsystem::Console).unwrap();
    }
}
