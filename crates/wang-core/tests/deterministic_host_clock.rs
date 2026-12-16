#![cfg(not(target_arch = "wasm32"))]

use std::time::Duration;
use wang_core::{driver::build_sources, Host, Vm};

#[derive(Default)]
struct FrameHost {
    wall_ms: i64,
    elapsed: Duration,
    reads: Vec<&'static str>,
    out: String,
    err: String,
}

impl Host for FrameHost {
    fn print(&mut self, text: &str) {
        self.out.push_str(text);
    }

    fn eprint(&mut self, text: &str) {
        self.err.push_str(text);
    }

    fn now_ms(&mut self) -> i64 {
        self.reads.push("wall");
        self.wall_ms
    }

    fn monotonic_elapsed(&mut self) -> Duration {
        self.reads.push("monotonic");
        self.elapsed
    }
}

fn frame(vm: &mut Vm<FrameHost>, wall_ms: i64, monotonic_us: u64, monotonic_ms: u64) {
    let host = vm.host();
    host.wall_ms = wall_ms;
    host.elapsed = Duration::from_micros(monotonic_us);

    assert_eq!(vm.run().unwrap(), 0);
    let host = vm.host();
    assert_eq!(
        std::mem::take(&mut host.reads),
        ["wall", "monotonic", "monotonic"],
    );
    assert!(host.err.is_empty());
    let output = std::mem::take(&mut host.out);
    let mut lines = output.lines();
    assert_eq!(lines.next().unwrap().parse::<i64>().unwrap(), wall_ms);
    assert_eq!(lines.next().unwrap().parse::<u64>().unwrap(), monotonic_us);
    let envelope: serde_json::Value = serde_json::from_str(lines.next().unwrap()).unwrap();
    assert_eq!(
        envelope,
        serde_json::json!({"ok": true, "kind": "", "message": "", "path": "", "value": monotonic_ms}),
    );
    assert_eq!(lines.next(), None);
}

#[test]
fn injected_monotonic_clock_is_shared_by_time_and_sys_and_isolated_per_vm() {
    let checked = build_sources(
        "main.wang",
        &[(
            "main.wang".into(),
            r#"
fn main() {
    Io.Println(Time.NowMs());
    Io.Println(Time.NowUs());
    Io.Println(Json.Stringify(Sys.OsMonotonicMs()));
}
"#
            .into(),
        )],
    )
    .unwrap();
    let mut first = Vm::new(FrameHost::default());
    let mut second = Vm::new(FrameHost::default());
    first.load(checked.clone(), false).unwrap();
    second.load(checked, false).unwrap();

    frame(&mut first, 100_003, 1999, 1);
    frame(&mut second, 800_009, 999, 0);
    // Wall time may step back independently while elapsed time advances.
    frame(&mut first, 100_001, 2501, 2);
    frame(&mut second, 800_010, 999, 0);
}
