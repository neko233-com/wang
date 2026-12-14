//! Source-only: running this program requires five external releases.
use super::{check, reject_select};
use wang_core::{
    ast::ExprId,
    checker::Res,
    ir::{AsyncOutput, ResumeSlot, TYPED_ASYNC_ENABLED},
};
const SOURCE: &str = include_str!("typed_unit_scheduled_workers.wang.txt");

#[test]
fn unit_range_scheduled_binds_two_starts_to_different_owner_roles() {
    let result = check(SOURCE);
    if !TYPED_ASYNC_ENABLED {
        assert!(result.is_err(), "no inline fallback");
        return;
    }
    let p = result.unwrap();
    let child = format!("m{}::scheduled", p.entry);
    let parent = format!("m{}::parent", p.entry);
    let s = p.async_scheduled_for(&child).unwrap();
    assert_eq!(s.child_key(), child);
    assert_eq!(s.parent_key(), parent);
    assert_eq!(p.async_scheduled_for(&parent), Some(s));
    assert!(p
        .async_scheduled_for(&format!("m{}::gated", p.entry))
        .is_none());
    assert!(s.matches(&p));
    assert!(p.may_unwind_fallible_task(&child));
    assert!(!p.is_async_driver(&parent));
    assert!(p.async_scope_parent(&parent).is_none());
    assert!(p.async_select_scope_for(&child).is_none());
    assert!(
        matches!(&p.resolutions[s.worker_ref() as usize],Res::FnRef{module,name} if *module==p.entry && name=="parent")
    );
    let distinct = [s.launch(), s.root_start(), s.child_start()];
    assert_ne!(s.root_start(), s.child_start());
    for id in 0..p.resolutions.len() as ExprId {
        assert_eq!(p.async_scheduled_site(id).is_some(), distinct.contains(&id));
        if [s.root_start(), s.child_start()].contains(&id) {
            let start = p.async_start(id).unwrap();
            assert_eq!(start.target, child);
            assert_eq!(start.result, AsyncOutput::Unit);
        } else {
            assert!(p.async_start(id).is_none());
        }
    }
    let mut events = std::collections::BTreeSet::new();
    for id in distinct
        .into_iter()
        .chain(s.targets())
        .chain(s.ready_receives())
        .chain([s.worker_ref()])
    {
        assert!(events.insert(id));
    }
    let plan = p.continuation(&child).unwrap();
    assert_eq!(plan.slots, [ResumeSlot::Task; 4]);
    assert_eq!(
        (plan.packed_targets(), plan.packed_edges()),
        (0xe24f0034, 0x602)
    );
    let [a, step, z] = &plan.sites[..] else {
        panic!()
    };
    assert_eq!([a.task_slot, step.task_slot, z.task_slot], [0, 1, 3]);
    let other = step.alternate_task.unwrap();
    assert_eq!((other.slot, other.iterations), (2, 0b0011));
    assert_eq!(
        (step.incoming_mask, step.writeback_mask, step.outgoing_mask),
        (7, 4, 6)
    );
    assert_eq!(plan.counted_loop.as_ref().unwrap().break_at, None);
    assert!(plan
        .unit_await
        .as_ref()
        .unwrap()
        .matches(&p, &p.functions[&child], plan));
}

#[test]
fn unit_range_scheduled_keeps_roles_under_renaming_and_rejects_the_old_witness() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let source = SOURCE
        .replace("scheduled(", "observe(")
        .replace("parent", "forwarder")
        .replace("held", "external")
        .replace("gated", "blocking")
        .replace("scheduled-release-", "phase-");
    let p = check(SOURCE).unwrap();
    let q = check(&format!("fn extra() -> int {{return 17;}}\n{source}")).unwrap();
    let before = p
        .async_scheduled_for(&format!("m{}::scheduled", p.entry))
        .unwrap();
    let after = q
        .async_scheduled_for(&format!("m{}::observe", q.entry))
        .unwrap();
    assert_ne!(before.launch(), after.launch());
    assert!(after.matches(&q));
    assert!(!before.matches(&q));
}

#[test]
fn unit_range_scheduled_rejects_aliases_reentry_and_linked_callbacks() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (from, to) in [
        ("Task.Launch(parent,", "Task.LaunchScoped(parent,"),
        (
            "Task.Launch(parent,",
            "Task.LaunchWith(Cancel.Token(), parent,",
        ),
        ("parent, a, l, held, z", "parent, a, l, r, z"),
        ("parent, a, l, held, z", "parent, a, held, l, z"),
        ("parent, a, l, held, z", "parent, a, held, held, z"),
        ("scheduled(a, l, r, z)", "scheduled(a, r, l, z)"),
        (
            "scheduled(first, left, right, last);",
            "scheduled(first, right, left, last);",
        ),
        (
            "scheduled(first, left, right, last);",
            "let leaked=scheduled(first, left, right, last);",
        ),
        (
            "scheduled(first, left, right, last);",
            "scheduled(first, left, right, last); scheduled(first, left, right, last);",
        ),
        (
            "let scope = Task.Launch(parent,",
            "let copy = Task.Launch(parent,a,l,held,z); let scope = Task.Launch(parent,",
        ),
        (
            "let pending = scheduled(",
            "let copy = scheduled(a,l,r,z); let pending = scheduled(",
        ),
        (
            "fn main() {",
            "fn hidden(t:Task){ parent(t,t,t,t); } fn main() {",
        ),
        (
            "fn main() {",
            "fn hidden(t:Task){ Task.Launch(parent,t,t,t,t); } fn main() {",
        ),
        (
            "fn main() {",
            "fn hidden(){ Task.Launch(main); } fn main() {",
        ),
    ] {
        reject_select(SOURCE, from, to);
    }
}

#[test]
fn unit_range_scheduled_requires_each_barrier_and_the_independent_external_task() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (from, to) in [
        ("Channel.Create(4)", "Channel.Create(5)"),
        ("ready.Receive();", ""),
        (
            "let held = Task.Launch(gated, ready, late);",
            "let held = Task.Launch(gated, ready, gr);",
        ),
        (
            "let held = Task.Launch(gated, ready, late);",
            "let held = r;",
        ),
        ("let scope = Task.Launch(", "var scope = Task.Launch("),
        ("scheduled-release-alternate", "scheduled-release-first"),
        (
            "while !Fs.Exists(\"scheduled-release-scope\") { Time.SleepMs(2); }",
            "",
        ),
        ("Time.SleepMs(2);", "Time.SleepMs(3);"),
        ("Assert(!r.Join());", "Assert(r.Join());"),
        ("Assert(l.Join());", "Assert(r.Join());"),
        ("Assert(z.Join());", ""),
        ("Assert(scope.Cancel());", "Assert(held.Cancel());"),
        ("Assert(!scope.Join());", "Assert(!r.Join());"),
        ("Assert(!held.IsDone());", "Assert(!scope.IsDone());"),
        ("late.Send(1);", "gz.Send(1);"),
        ("Assert(held.Join());", "Assert(a.Join());"),
        ("!(i < 2) && i <= 3", "i >= 2"),
        ("!(i < 2) && i <= 3", "i % 2 == 0"),
        ("i <= 3", "sum <= 3"),
        ("if i == 1", "if i == 0"),
        ("sum == 4", "sum == 2"),
    ] {
        reject_select(SOURCE, from, to);
    }
}
