use std::path::PathBuf;
use std::sync::Arc;

use super::{Declined, Eligibility};
use crate::checker::CheckedProject;
use crate::driver::{build_sources, Build};
use crate::wanglib::{encode_for, open_bytes, ABI_VERSION};

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

fn assert_declines(source: &str, reason: Declined) {
    let project = checked(source); // The proof never becomes a language diagnostic.
    assert_eq!(Eligibility::prove(&project).err(), Some(reason));
}

const ORDINARY: &str = r#"
fn initial() -> int64 { return 19; }
let initial_value: int64 = initial();

fn leaf(out: Channel<int64>) { out.TrySend(initial_value); }
fn worker(out: Channel<int64>) {
    let child = Task.LaunchScoped(leaf, out);
    Assert(child.Join());
}
fn main() {
    let out: Channel<int64> = Channel.Create(1);
    let parent = Task.LaunchWith(Cancel.Token(), worker, out);
    Assert(parent.Join());
}
"#;

#[test]
fn live_source_and_abi2_import_each_prove_their_own_entry() {
    let source = checked(ORDINARY);
    let entry = &source.functions[&source.main_key().unwrap()];
    let proof = Eligibility::prove(&source).unwrap();
    assert!(proof.matches(&source, entry));
    let copied_entry = (*entry).clone();
    assert!(!proof.matches(&source, &copied_entry));
    assert_eq!(ABI_VERSION, 2);
    let archive = encode_for(
        &Build::from_checked(source.clone(), PathBuf::from("."), "closed-root", "1.0.0"),
        "server",
    ).unwrap();
    let cold = open_bytes(&archive).unwrap().program;
    let cold_entry = &cold.functions[&cold.main_key().unwrap()];
    assert!(!proof.matches(&cold, cold_entry));
    assert!(Eligibility::prove(&cold).unwrap().matches(&cold, cold_entry));
}

#[test]
fn actual_fallible_frame_and_locally_produced_deadline_sites_are_closed() {
    let project = checked(r#"
        fn leaf() { Assert(true); }
        async fn observe(target: Task) {
            let ready = await target.Join();
        }
        async fn local(ms: int32, output: Channel<int64>, owner: Arc<int64>) {
            let d = Task.AfterMs(ms);
            let ready = await d.Join();
            if (ready) { output.TrySend(owner.Get()); }
        }
        fn main() {
            let finite = Task.LaunchFallible(leaf);
            let resumed = Task.LaunchResumable(observe, finite);
            let out: Channel<int64> = Channel.Create(1);
            let value: int64 = 17;
            let ms: int32 = 0;
            let owner = Arc.New(value);
            let taken = Task.LaunchResumable(local, ms, out, owner);
            Assert(resumed.Join() && taken.Join());
        }
    "#);
    assert_eq!(project.resumable_tasks.len(), 2);
    assert!(project.resumable_tasks.values().any(|plan| plan.deadline_start.is_some()));
    assert!(Eligibility::prove(&project).is_ok());
}

#[test]
fn a_known_work_producer_may_run_in_main_but_not_in_a_replayed_initializer() {
    const VALUES: &str = r#"
        fn leaf() {}
        fn setup() -> int64 {
            let child = Task.Launch(leaf);
            return 9;
        }
    "#;
    let owned = checked(&format!("{VALUES}\nfn main() {{ let value = setup(); }}"));
    assert!(Eligibility::prove(&owned).is_ok());
    assert_declines(
        &format!("{VALUES}\nlet early: int64 = setup();\nfn main() {{ let value = setup(); }}"),
        Declined::UnownedProducer,
    );
}

#[test]
fn detached_work_is_a_boundary_only_when_in_the_executable_closure() {
    let unrelated = checked(r#"
        fn idle() {}
        fn not_called() { wang func idle(); }
        fn main() { return; wang func idle(); }
    "#);
    assert!(Eligibility::prove(&unrelated).is_ok());
    assert_declines(r#"
        fn idle() {}
        fn a_worker() { wang func idle(); }
        fn main() { Task.Launch(a_worker); }
    "#, Declined::Detached);
}

#[test]
fn legitimate_reentry_and_opaque_callbacks_do_not_become_empty_edges() {
    assert_declines(r#"
        fn handler(request: string) -> string { return request; }
        fn main() { Http.Serve(8080, "handler"); }
    "#, Declined::Reentry);
    assert_declines(r#"
        extern fn host_value() -> int64;
        fn main() { let value = host_value(); }
    "#, Declined::Opaque);
    assert_declines(r#"
        fn transform(value: int32) -> int32 { return value + 1; }
        fn main() {
            let values: List<int32> = [1, 2];
            let result = values.Map(transform);
        }
    "#, Declined::Opaque);
}
