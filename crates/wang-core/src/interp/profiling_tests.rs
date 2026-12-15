use std::collections::BTreeMap;
use std::sync::Arc;

use crate::host::StdHost;
use crate::profiler::Profiler;
use crate::scheduler::{OwnedScheduler, SchedulerBinding};

use super::Vm;

const SOURCE: &str = include_str!("../../tests/fixtures/profile_owner.wang.txt");

fn loaded_root(owner: &str) -> Vm<StdHost> {
    let source = SOURCE.replace("_proof", owner);
    let project =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
    let mut vm = Vm::new(StdHost::with_args(Vec::new()));
    vm.load(project, false).unwrap();
    vm.scheduler = Some(SchedulerBinding::Owned(OwnedScheduler::new(
        1,
        vm.fs_grants.clone(),
    )));
    vm
}

fn assert_profile(profiler: &Profiler, owner: &str) {
    let expected = ["ordinary", "nested_child", "ordinary_leaf", "detached", "detached_leaf"]
        .into_iter()
        .map(|name| (format!("m0::{name}{owner}"), 1))
        .chain(std::iter::once(("m0::main".to_string(), 1)))
        .collect::<BTreeMap<String, u64>>();
    let observed = profiler
        .report()
        .into_iter()
        .map(|entry| (entry.name, entry.calls))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(observed, expected);
    let tags = profiler.worker_samples();
    assert_eq!(tags.get("main"), Some(&1));
    assert_eq!(tags.values().sum::<u64>(), 6);
    assert!(tags.keys().all(|tag| tag == "main"
        || tag.strip_prefix("worker-").is_some_and(|index| index.parse::<usize>().is_ok())));
    assert_eq!(profiler.workers(), tags.len());
    assert_eq!(profiler.samples(), 6);
    assert_eq!(profiler.skipped(), 0);
}

#[test]
fn profile_samples_follow_their_admitting_root_and_exclude_unprofiled_workers() {
    let (mut a, mut b, mut c) = (loaded_root("_alpha"), loaded_root("_beta"), loaded_root("_gamma"));
    a.enable_profiler();
    a.profiler().unwrap().set_sample_rate(1.0);
    let retired_a = Arc::downgrade(&a.profiler().unwrap().shared());
    b.enable_profiler();
    b.profiler().unwrap().set_sample_rate(1.0);
    let retired_b = Arc::downgrade(&b.profiler().unwrap().shared());

    // Deterministic ordering: B is already enabled when all of A's real work runs.
    let a_exit = a.run();
    let a_b_seen = b.profiler().unwrap().samples();
    let c_exit = c.run();
    let b_pre_run = b.profiler().unwrap().samples();
    let b_exit = b.run();

    // Keep only the reports, then drain all three owners before checking metrics.
    let a_profile = a.profiler.take().unwrap();
    let b_profile = b.profiler.take().unwrap();
    let c_unprofiled = c.profiler().is_none();
    let joined = [a, b, c].map(|vm| vm.finish_owned_workers());
    assert!(joined.into_iter().all(|result|
        result.is_some_and(|shutdown| shutdown.joined > 0 && shutdown.panicked == 0)));

    assert_eq!((a_exit.unwrap(), b_exit.unwrap(), c_exit.unwrap()), (0, 0, 0));
    assert_eq!(a_b_seen, 0);
    assert_eq!(b_pre_run, 0);
    assert!(c_unprofiled);
    assert_profile(&a_profile, "_alpha");
    assert_profile(&b_profile, "_beta");

    drop(a_profile);
    drop(b_profile);
    assert!(retired_a.upgrade().is_none());
    assert!(retired_b.upgrade().is_none());
}
