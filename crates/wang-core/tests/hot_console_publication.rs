//! Rust host witness for real checked VM preserving publication.
use std::{
    collections::VecDeque,
    sync::{Arc, Weak},
};

use wang_core::{driver::build_sources, CheckedProject, Host, Value, Vm};

#[derive(Default)]
struct ConsoleHost {
    calls: Vec<(bool, String)>,
    input: VecDeque<String>,
    reads: usize,
    inactive_generation: Option<Weak<CheckedProject>>,
    retired_at_write: Vec<bool>,
}

impl ConsoleHost {
    fn record(&mut self, stderr: bool, text: &str) {
        self.calls.push((stderr, text.into()));
        if let Some(old) = &self.inactive_generation {
            self.retired_at_write.push(old.upgrade().is_none());
        }
    }

    fn writes(&self) -> Vec<(bool, &str)> {
        self.calls
            .iter()
            .map(|(stderr, text)| (*stderr, text.as_str()))
            .collect()
    }
}

impl Host for ConsoleHost {
    fn print(&mut self, text: &str) {
        self.record(false, text);
    }
    fn eprint(&mut self, text: &str) {
        self.record(true, text);
    }
    fn now_ms(&mut self) -> i64 {
        0
    }
    fn read_line(&mut self) -> Option<String> {
        self.reads += 1;
        self.input.pop_front()
    }
}

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

const INITIAL: &str = r#"
hot var visits: int = 7;
fn current() -> int { return visits; }
fn read_later() -> string { return Io.ReadLine(); }
"#;

fn current(vm: &mut Vm<ConsoleHost>) -> i64 {
    let Value::Int(value) = vm.run_function(0, "current", Vec::new()).unwrap() else {
        panic!("expected hot integer");
    };
    value
}

#[test]
fn failed_hot_initialization_never_writes_or_consumes_host_console() {
    let prior = checked(INITIAL);
    let mut host = ConsoleHost::default();
    host.input.push_back("held input".into());
    let mut vm = Vm::new(host);
    vm.load(prior.clone(), false).unwrap();

    let later_failure = checked(
        r#"
hot var visits: int = 100;
fn write_first() -> int {
    visits += 50;
    Io.Print("provisional-out");
    Io.Eprintln("provisional-err");
    return visits;
}
fn reject_later() -> int { Panic("reject after provisional output"); return 0; }
var prepared: int = write_first();
var rejected: int = reject_later();
"#,
    );
    let failure = vm.load(later_failure, true).unwrap_err();
    assert!(
        failure[0]
            .message
            .contains("reject after provisional output"),
        "{failure:?}"
    );
    assert_eq!(current(&mut vm), 7);
    assert!(vm.host().calls.is_empty());
    assert_eq!(vm.reload_count, 0);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &prior));

    let read_during_init = checked(
        r#"
hot var visits: int = 200;
fn attempt_read() -> string {
    Io.Println("discard before refusing read");
    return Io.ReadLine();
}
var consumed: string = attempt_read();
"#,
    );
    let failure = vm.load(read_during_init, true).unwrap_err();
    assert_eq!(
        failure[0].code.as_deref(),
        Some("E_HOT_RELOAD_UNCOMMITTED_IO"),
        "{failure:?}"
    );
    assert!(failure[0].message.contains("Io.ReadLine"), "{failure:?}");
    assert!(Arc::ptr_eq(vm.project().unwrap(), &prior));
    assert_eq!(current(&mut vm), 7);
    assert_eq!(vm.reload_count, 0);
    assert!(vm.host().calls.is_empty());
    assert_eq!(vm.host().reads, 0);
    let saved = vm.run_function(0, "read_later", Vec::new()).unwrap();
    assert!(matches!(saved, Value::Str(text) if text.as_ref() == "held input"));
    assert_eq!(vm.host().reads, 1);
}

#[test]
fn committed_hot_console_preserves_write_order_after_inactive_generation_retires() {
    let initial = checked(
        r#"
hot var visits: int = 7;
fn announce_cold() -> int { Io.Println("cold"); return 1; }
var enabled: int = announce_cold();
"#,
    );
    let retired = Arc::downgrade(&initial);
    let mut vm = Vm::new(ConsoleHost::default());
    vm.load(initial, false).unwrap();
    assert_eq!(vm.host().writes(), vec![(false, "cold\n")]);
    assert!(retired.upgrade().is_some());
    vm.host().inactive_generation = Some(retired.clone());

    let next = checked(
        r#"
hot var visits: int = 100;
fn write_next() -> int {
    Io.Print("one");
    Io.Eprintln("two");
    visits += 1;
    return visits;
}
var prepared: int = write_next();
fn write_later() -> int { Io.Println("four"); return 0; }
fn current() -> int { return visits; }
fn last_write() -> int { Io.Println("three"); return prepared; }
var finished: int = last_write();
"#,
    );
    vm.load(next.clone(), true).unwrap();
    assert!(Arc::ptr_eq(vm.project().unwrap(), &next));
    assert_eq!(vm.reload_count, 1);
    assert_eq!(current(&mut vm), 8);
    assert!(retired.upgrade().is_none());
    assert_eq!(vm.host().retired_at_write, [true, true, true]);
    assert_eq!(
        vm.host().writes(),
        vec![
            (false, "cold\n"),
            (false, "one"),
            (true, "two\n"),
            (false, "three\n")
        ]
    );

    vm.run_function(0, "write_later", Vec::new()).unwrap();
    assert_eq!(vm.host().writes().last(), Some(&(false, "four\n")));
}

#[test]
fn hot_console_write_limit_aborts_without_output_and_keeps_prior_hot_state() {
    let prior = checked(INITIAL);
    let mut vm = Vm::new(ConsoleHost::default());
    vm.load(prior.clone(), false).unwrap();
    let program = |writes: usize, text_bytes: usize| {
        let text = "x".repeat(text_bytes);
        checked(&format!(
            r#"
hot var visits: int = 100;
fn emit() -> int {{
    var i: int = 0;
    visits += 50;
    while (i < {writes}) {{
        Io.Print("{text}");
        i += 1;
    }}
    return i;
}}
var attempted: int = emit();
fn current() -> int {{ return visits; }}
"#
        ))
    };
    // Empty writes cannot bypass the entry bound. 1,024 writes of 1,025
    // bytes exceed the byte bound without crossing the entry bound.
    for (writes, text_bytes) in [(1_025, 0), (1_024, 1_025)] {
        let failure = vm.load(program(writes, text_bytes), true).unwrap_err();
        assert_eq!(
            failure[0].code.as_deref(),
            Some("E_HOT_RELOAD_OUTPUT_LIMIT"),
            "{failure:?}"
        );
        assert_eq!(vm.reload_count, 0);
        assert!(Arc::ptr_eq(vm.project().unwrap(), &prior));
        assert_eq!(current(&mut vm), 7);
        assert!(vm.host().calls.is_empty());
    }

    // Simultaneously reaching both bounds exactly is allowed.
    vm.load(program(1_024, 1_024), true).unwrap();
    assert_eq!(vm.reload_count, 1);
    assert_eq!(current(&mut vm), 57);
    assert_eq!(vm.host().calls.len(), 1_024);
    assert!(vm
        .host()
        .calls
        .iter()
        .all(|(stderr, text)| !stderr && text.len() == 1_024));
}
