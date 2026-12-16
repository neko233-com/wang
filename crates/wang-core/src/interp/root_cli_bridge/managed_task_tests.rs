use super::*;
use crate::builtins::TaskOutcome;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

fn stock_file(source: &str) -> crate::driver::FreshCliSource {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let file = std::env::temp_dir().join(format!(
        "wang-managed-task-{}-{}.wang", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed),
    ));
    let mut output = std::fs::File::create_new(&file).unwrap();
    output.write_all(source.as_bytes()).unwrap();
    drop(output);
    let discovered = crate::manifest::Project::discover(&file).unwrap();
    let checked = crate::driver::build_fresh_cli_source(&discovered, None);
    std::fs::remove_file(&file).unwrap();
    checked.expect("checked authored source")
}

fn terminal(_: &[Diagnostic]) -> std::convert::Infallible {
    // A genuine custody failure must not unwind across the original workers.
    std::process::exit(96)
}

#[test]
fn managed_source_transfers_the_exact_observer_after_lexical_aliases_drop() {
    let checked = stock_file(r#"
        fn produce() {}
        fn relay(subject: Task, gate: Channel<int64>) {
            let release = gate.Receive();
            AssertEq(release, 17);
            Assert(subject.IsCompleted());
        }
        fn main() {
            let gate: Channel<int64> = Channel.Create(1);
            {
                let original: Task = Task.Launch(produce);
                let alias: Task = original;
                Assert(alias.Join());
                Task.Launch(relay, alias, gate);
            }
            Assert(gate.TrySend(17));
        }
    "#);
    let mut witness = None;
    assert_eq!(Vm::<StdHost>::run_managed_task_input(
        checked, vec![], &mut terminal, Some(&mut witness),
    ).unwrap(), 0);
    let proof = witness.unwrap();
    assert_eq!(proof.outcomes, [TaskOutcome::Completed, TaskOutcome::Completed]);
    assert_eq!(proof.slots.len(), 2);
    assert!(!proof.slots[0].ptr_eq(&proof.slots[1]));
    assert!(proof.slots.iter().all(|slot| slot.upgrade().is_none()));
    assert!(matches!(proof.physical, Some((joined, 0)) if joined > 0));
}

#[test]
fn managed_source_cancels_and_refuses_erased_authority() {
    let checked = stock_file(r#"
        fn produce(gate: Channel<int64>) {
            let release = gate.Receive();
            AssertEq(release, 17);
        }
        fn main() {
            let gate: Channel<int64> = Channel.Create(1);
            let original: Task = Task.Launch(produce, gate);
            let alias: Task = original;
            Assert(alias.Cancel());
            AssertEq(original.Join(), false);
            Assert(alias.IsCancelled());
        }
    "#);
    let mut witness = None;
    assert_eq!(Vm::<StdHost>::run_managed_task_input(
        checked, vec![], &mut terminal, Some(&mut witness),
    ).unwrap(), 0);
    let proof = witness.unwrap();
    assert_eq!(proof.outcomes, [TaskOutcome::Cancelled]);
    assert!(matches!(proof.physical, Some((joined, 0)) if joined > 0));
    assert_eq!(proof.slots.len(), 1);
    assert!(proof.slots[0].upgrade().is_none());

    let erased = stock_file(r#"
        fn produce() {}
        fn main() {
            let original: Task = Task.Launch(produce);
            let erased: any = original;
        }
    "#);
    let mut rejected = None;
    let error = Vm::<StdHost>::run_managed_task_input(
        erased, vec![], &mut terminal, Some(&mut rejected),
    ).unwrap_err();
    let FreshCliFailure::Load(diagnostics) = error else { panic!("managed refusal was not pre-admission") };
    assert_eq!(diagnostics[0].code.as_deref(), Some("E_TASK_CARRIER_UNPROVEN"));
    assert!(rejected.is_none());
}
