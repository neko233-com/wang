//! A finite request completes in the while condition. Publication is an
//! in-memory slot handoff, not a reentrant VM call or a background thread.
use std::collections::VecDeque;
use std::sync::{Arc, Weak};

use wang_core::{
    driver::build_sources, interp::ReloadSlot, BufferHost, CheckedProject, Host, Value, Vm,
};

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

const OLD: &str = r#"
extern fn offer();
hot var served: int = 0;
fn serve_one() -> bool {
    Io.Println("old");
    offer();
    served += 1;
    Io.Println(served);
    return served < 3;
}
fn main() { while (serve_one()) {} }
"#;

const NEW: &str = r#"
hot var served: int = 900;
fn serve_one() -> bool {
    Io.Println("new");
    served += 10;
    Io.Println(served);
    return false;
}
fn main() { while (serve_one()) {} }
"#;

#[derive(Default)]
struct Offers {
    capture: BufferHost,
    slot: Option<ReloadSlot>,
    queued: VecDeque<Arc<CheckedProject>>,
    on_first_diagnostic: Option<Arc<CheckedProject>>,
    requests: usize,
}

impl Host for Offers {
    fn print(&mut self, text: &str) {
        self.capture.print(text);
    }

    fn eprint(&mut self, text: &str) {
        self.capture.eprint(text);
        if let Some(next) = self.on_first_diagnostic.take() {
            Vm::<Self>::publish_reload_with_notice(
                self.slot.as_ref().unwrap(), next, "retry committed".into(),
            );
        }
    }

    fn now_ms(&mut self) -> i64 {
        0
    }

    fn call_extern(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        assert_eq!(name, "offer");
        assert!(args.is_empty());
        self.requests += 1;
        if let Some(next) = self.queued.pop_front() {
            Vm::<Self>::publish_reload_with_notice(
                self.slot.as_ref().unwrap(), next, format!("commit {}", self.requests),
            );
        }
        Ok(Value::Void)
    }
}

fn installed(source: &str) -> (Vm<Offers>, Weak<CheckedProject>) {
    let mut vm = Vm::new(Offers::default());
    let slot = vm.reload_slot();
    vm.host().slot = Some(slot);
    let old = checked(source);
    let retired = Arc::downgrade(&old);
    vm.load(old, false).unwrap();
    (vm, retired)
}

fn assert_committed(
    vm: &mut Vm<Offers>,
    retired: &Weak<CheckedProject>,
    calls: usize,
    output: &str,
) {
    assert_eq!(vm.host().capture.take_out(), output);
    assert_eq!(vm.host().requests, calls);
    assert_eq!(vm.reload_count, 1);
    assert!(vm.reload_slot().lock().unwrap().is_none());
    assert!(retired.upgrade().is_none());
}

#[test]
fn completes_the_inflight_condition_before_starting_the_new_generation() {
    let (mut vm, retired) = installed(OLD);
    let next = checked(NEW);
    let current = Arc::downgrade(&next);
    vm.host().queued.push_back(next);
    assert_eq!(vm.run().unwrap(), 0);
    assert_committed(&mut vm, &retired, 1, "old\n1\nnew\n11\n");
    assert_eq!(vm.host().capture.take_err(), "commit 1\n");
    assert!(Arc::ptr_eq(vm.project().unwrap(), &current.upgrade().unwrap()));
    drop(vm);
    assert!(current.upgrade().is_none());
}

#[test]
fn rejected_library_preserves_service_until_the_following_offer() {
    let (mut vm, retired) = installed(OLD);
    let library = checked("fn read() -> int { return 3; }");
    let rejected = Arc::downgrade(&library);
    vm.host().queued.extend([library, checked(NEW)]);
    assert_eq!(vm.run().unwrap(), 0);
    assert_committed(&mut vm, &retired, 2, "old\n1\nold\n2\nnew\n12\n");
    assert!(rejected.upgrade().is_none());
    let errors = vm.host().capture.take_err();
    assert_eq!(errors.matches("hot-swap rejected").count(), 1);
    assert!(errors.contains("no `fn main()`"));
    assert!(!errors.contains("commit 1"));
    assert!(errors.ends_with("commit 2\n"));
}

#[test]
fn a_retry_offered_during_the_first_rejection_waits_for_one_complete_condition() {
    let (mut vm, retired) = installed(OLD);
    vm.host().on_first_diagnostic = Some(checked(NEW));
    Vm::<Offers>::publish_reload(&vm.reload_slot(), checked("fn read() -> int { return 7; }"));
    assert_eq!(vm.run().unwrap(), 0);
    assert_committed(&mut vm, &retired, 1, "old\n1\nnew\n11\n");
    let errors = vm.host().capture.take_err();
    assert!(errors.contains("no `fn main()`"));
    assert!(errors.ends_with("retry committed\n"));
}

#[test]
fn final_false_condition_leaves_publication_for_the_next_run() {
    let (mut vm, retired) = installed(&OLD.replace("served < 3", "false"));
    vm.host().queued.push_back(checked(NEW));
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().capture.take_out(), "old\n1\n");
    assert_eq!(vm.reload_count, 0);
    assert!(vm.reload_slot().lock().unwrap().is_some());
    assert_eq!(vm.run().unwrap(), 0);
    assert_committed(&mut vm, &retired, 1, "new\n11\n");
}

#[test]
fn nested_and_named_loops_finish_the_whole_old_batch() {
    let source = OLD.replace(
        "fn main() { while (serve_one()) {} }",
        "fn batch() -> int { while (serve_one()) {} return served; }
         fn main() { Io.Println(batch()); Io.Println(99); }",
    );
    for named in [false, true] {
        let (mut vm, retired) = installed(&source);
        vm.host().queued.push_back(checked(NEW));
        if named {
            let reply = vm.run_function(0, "batch", vec![]).unwrap();
            assert!(matches!(reply, Value::Int(3)));
            assert_eq!(vm.reload_count, 0);
            assert!(vm.reload_slot().lock().unwrap().is_some());
        }
        assert_eq!(vm.run().unwrap(), 0);
        let expected = if named {
            "old\n1\nold\n2\nold\n3\nnew\n13\n"
        } else {
            "old\n1\nold\n2\nold\n3\n3\nnew\n13\n"
        };
        assert_committed(&mut vm, &retired, 3, expected);
    }
}

#[test]
fn cold_initializer_does_not_take_the_offer_at_depth_one() {
    let mut vm = Vm::new(Offers::default());
    let slot = vm.reload_slot();
    vm.host().slot = Some(slot);
    vm.host().queued.push_back(checked(NEW));
    let source = OLD.replace(
        "fn main() { while (serve_one()) {} }",
        "fn batch() -> int { while (serve_one()) {} return served; }
         var booted: int = batch();
         fn main() { Io.Println(booted); }",
    );
    let old = checked(&source);
    let retired = Arc::downgrade(&old);
    vm.load(old, false).unwrap();
    assert_eq!(vm.reload_count, 0);
    assert!(vm.reload_slot().lock().unwrap().is_some());
    assert_eq!(vm.run().unwrap(), 0);
    assert_committed(&mut vm, &retired, 3, "old\n1\nold\n2\nold\n3\nnew\n13\n");
}

#[test]
fn nonempty_body_keeps_its_original_statement_boundary() {
    // Offer in the last body statement, not in the condition. The next
    // condition still runs before the next pre-existing body checkpoint.
    let source = OLD
        .replace("    offer();", "")
        .replace("(serve_one()) {}", "(serve_one()) { offer(); }");
    let (mut vm, retired) = installed(&source);
    vm.host().queued.push_back(checked(NEW));
    assert_eq!(vm.run().unwrap(), 0);
    assert_committed(&mut vm, &retired, 1, "old\n1\nold\n2\nnew\n12\n");
}
