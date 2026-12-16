#![cfg(not(target_arch = "wasm32"))]

use std::{
    fs, io,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Value, Vm};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..64 {
            let dir = std::env::temp_dir().join(format!(
                "wang-hot-log-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("{err}"),
            }
        }
        panic!("no unused hot log fixture directory");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

fn number(vm: &mut Vm<BufferHost>, name: &str) -> i64 {
    let Value::Int(n) = vm.run_function(0, name, Vec::new()).unwrap() else {
        panic!("{name} did not return int");
    };
    n
}

fn record(bytes: &[u8], level: &str, message: &str) {
    assert_eq!(bytes.iter().filter(|&&byte| byte == b'\n').count(), 1);
    let row: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(row["level"], level);
    assert_eq!(row["message"], message);
    assert_eq!(row["logger"], "hot-reload-fixture");
}

fn prove_refusal(operation: &str, builtin: &str) {
    // The real logger stores configuration in thread-local state. Keep that
    // state inside one joined thread; no fixture-global reset or inherited
    // logger configuration from other VM tests is needed.
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let scratch = Scratch::new();
                let log = scratch.0.join("active.jsonl");
                let literal_path =
                    serde_json::to_string(&log.to_str().unwrap().replace('\\', "/")).unwrap();
                let old = checked(&format!(
                    r#"
hot var counter: int = 11;
fn cold() -> int {{
    Log.Configure({literal_path}, "info", 32768, 2);
    Log.SetAppender("both");
    Log.SetFormat("json");
    Log.SetLogger("hot-reload-fixture");
    Log.SetClock(1000);
    Log.Info("cold");
    return 1;
}}
let configured = cold();
fn probe() -> int {{ Assert(Log.Level() == "INFO"); return counter; }}
fn advance() -> int {{ counter += 1; return counter; }}
fn incumbent_output() -> int {{ Log.Info("incumbent"); return counter; }}
"#
                ));
                let bad = checked(&format!(
                    r#"
hot var counter: int = 999;
fn stage() -> int {{
    counter += 100;
    {operation}
    Panic("candidate ran its effect");
    return 0;
}}
let startup = stage();
fn probe() -> int {{ return -1; }}
"#
                ));
                let good = checked(
                    r#"
hot var counter: int = 999;
fn stage() -> int {
    Assert(Log.Level() == "INFO");
    Log.Flush();
    return 8;
}
let startup = stage();
fn probe() -> int { return counter + startup; }
fn committed_output() -> int {
    Log.Info("accepted-info");
    Log.Warn("accepted-warn");
    return probe();
}
"#,
                );
                let mut vm = Vm::new(BufferHost::new());
                vm.load(old.clone(), false).unwrap();
                assert_eq!(number(&mut vm, "advance"), 12);
                let original = fs::read(&log).unwrap();
                record(&original, "INFO", "cold");
                assert_eq!(vm.host().take_out().into_bytes(), original);
                assert!(vm.host().take_err().is_empty());

                let diagnostics = vm.load(bad, true).unwrap_err();
                assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
                assert_eq!(vm.reload_count, 0);
                assert_eq!(fs::read(&log).unwrap(), original);
                assert!(vm.host().take_out().is_empty());
                assert!(vm.host().take_err().is_empty());
                assert_eq!(number(&mut vm, "probe"), 12);
                let diagnostic = diagnostics
                    .iter()
                    .find(|d| d.code.as_deref() == Some("E_HOT_RELOAD_UNCOMMITTED_IO"))
                    .unwrap_or_else(|| panic!("missing Log gate: {diagnostics:?}"));
                assert!(diagnostic.message.contains(builtin), "{diagnostic:?}");
                let file = diagnostic.file.as_ref().unwrap();
                let line = file.line_col(diagnostic.span.unwrap().start).0;
                assert!(file.line_text(line).contains(builtin), "{diagnostic:?}");

                assert_eq!(number(&mut vm, "incumbent_output"), 12);
                let incumbent = vm.host().take_out().into_bytes();
                record(&incumbent, "INFO", "incumbent");
                assert!(vm.host().take_err().is_empty());
                let committed_before = [original, incumbent].concat();
                assert_eq!(fs::read(&log).unwrap(), committed_before);

                vm.load(good.clone(), true).unwrap();
                assert!(Arc::ptr_eq(vm.project().unwrap(), &good));
                assert_eq!(vm.reload_count, 1);
                assert_eq!(number(&mut vm, "probe"), 20);
                assert_eq!(fs::read(&log).unwrap(), committed_before);
                assert!(vm.host().take_out().is_empty());
                assert!(vm.host().take_err().is_empty());
                assert_eq!(number(&mut vm, "committed_output"), 20);
                let info = vm.host().take_out().into_bytes();
                let warn = vm.host().take_err().into_bytes();
                record(&info, "INFO", "accepted-info");
                record(&warn, "WARN", "accepted-warn");
                assert_eq!(
                    fs::read(&log).unwrap(),
                    [committed_before, info, warn].concat()
                );
            })
            .join()
            .unwrap();
    });
}

#[test]
fn hot_initializer_cannot_change_the_installed_logger_level() {
    prove_refusal(r#"Log.SetLevel("off");"#, "Log.SetLevel");
}

#[test]
fn hot_initializer_cannot_append_a_speculative_log_record() {
    prove_refusal(r#"Log.Info("candidate-info");"#, "Log.Info");
}
