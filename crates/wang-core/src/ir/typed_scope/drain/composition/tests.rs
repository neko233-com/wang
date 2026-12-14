use super::*;

const SOURCE: &str = include_str!("../../../../../tests/support/typed_unit_scope.wang.txt");

#[test]
fn unit_scope_composition_separates_identical_layouts_and_driver_entries() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    // Names are not the credential: even the colliding one-slot leaves
    // and the three-slot ancestor/parent carry their own body and site.
    let source = SOURCE
        .replace("drain_leaf", "other_leaf")
        .replace("nested_panic", "other_fault")
        .replace("exercise_scope", "three_modes")
        .replace("exercise_failure", "pair_case")
        .replace("exercise_ancestor", "self_case");
    let p = crate::driver::build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
    let d = p.async_drain.as_deref().unwrap();
    let c = d.composition.as_deref().unwrap();
    let f = p.async_failure.as_deref().unwrap();
    let a = p.async_ancestor.as_deref().unwrap();
    let scope = p.async_scope_parent(&c.choice.parent).unwrap();
    assert!(scope.matches(&p) && d.matches(&p) && f.matches(&p) && a.matches(&p));
    assert_eq!(p.resumable_tasks.len(), 6);
    assert_eq!(p.async_scopes.len(), 1);
    for id in c.prefix.calls {
        let mode = &p.functions[&c.prefix.mode];
        assert!(p.is_async_driver_call(id, mode.module, &mode.name));
        assert!(!p.is_async_driver_call(id, mode.module, &p.functions[f.driver_key()].name));
    }
    assert_eq!(p.async_drain_site(d.leaf_start()), Some(d));
    assert_eq!(p.async_failure_site(f.leaf_start()), Some(f));
    assert!(p.async_failure_site(d.leaf_start()).is_none());
    assert!(p.async_drain_site(f.leaf_start()).is_none());
    assert!(!p.owns_resumed_start(f.leaf_start(), d.leaf_key(), &[d.await_id()]));
    assert!(!p.owns_resumed_start(d.leaf_start(), f.leaf_key(), &[f.await_id()]));
    assert!(p.async_drain_for(a.child_key()).is_none());
    assert!(p.async_ancestor_for(d.parent_key()).is_none());
    assert!(p.async_scope_for_start(a.start()).is_none());
    assert!(p.async_ancestor_site(scope.start_id()).is_none());
    assert!(!p.owns_nested_worker(a.child_key()));
}

#[test]
fn unit_scope_composition_rejects_partial_roots_cross_edges_and_callback_aliases() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let source = SOURCE.replace("\r\n", "\n");
    for (old,new) in [
        ("exercise_scope(1);", "exercise_scope(0);"),
        ("exercise_failure();\n    exercise_ancestor();", "exercise_ancestor();\n    exercise_failure();"),
        ("exercise_ancestor();",""),
        ("exercise_failure();","exercise_failure(); exercise_failure();"),
        ("nested_panic(target);","drain_leaf(target);"),
        ("drain_leaf(target);","nested_panic(target);"),
        ("out.TrySend(owner.Get());","out.TrySend(77);"),
        ("gate.Send(1);\n        Assert(scope.Join());", "out.Send(1);\n        Assert(scope.Join());"),
        ("fn main()", "fn extra(a: Task, b: Task, c: Channel<int>) { Task.LaunchScoped(drain_scope, a, b, c); }\nfn main()"),
        ("gate.Send(1);\n}", "gate.Send(1);\n    exercise_ancestor();\n}"),
    ] {
        let changed = source.replacen(old,new,1);
        assert_ne!(source,changed,"missing negative mutation {old}");
        let errors = crate::driver::build_sources("main.wang",&[("main.wang".into(),changed)])
            .err().unwrap_or_else(||panic!("accepted {old} -> {new}"));
        assert!(errors.iter().any(|e|e.code.as_deref()==Some("E_ASYNC_UNPROVEN")),
            "{old} -> {new}: {errors:?}");
    }
}

#[test]
fn unit_scope_composition_rechecks_all_effects_and_rejects_downgrade() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let d = p.async_drain.as_deref().unwrap();
    let c = d.composition.as_deref().unwrap();
    let f = p.async_failure.as_deref().unwrap();
    let a = p.async_ancestor.as_deref().unwrap();
    let scope = p.async_scope_parent(&c.choice.parent).unwrap();
    for id in [
        c.prefix.calls[1],
        c.effect[0],
        c.choice.send.id,
        f.release(),
        f.leaf_start(),
        a.join(),
        d.announce(),
        d.root.release.id,
    ] {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = Res::None;
        assert!(
            !d.matches(&changed)
                && !f.matches(&changed)
                && !a.matches(&changed)
                && !scope.matches(&changed),
            "stale effect {id}"
        );
    }
    let mut altered = (*p).clone();
    altered
        .resumable_tasks
        .get_mut(a.child_key())
        .unwrap()
        .sites[0]
        .task_slot = 1;
    assert!(!d.matches(&altered) && !f.matches(&altered));
    let mut stripped = (*p).clone();
    stripped.async_drain = None;
    assert!(!a.matches(&stripped) && !f.matches(&stripped));
    stripped.async_failure = None;
    assert!(!a.matches(&stripped));

    let mut stale = (*p).clone();
    let mode = stale
        .functions
        .get_mut(&c.prefix.mode)
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let Stmt::If { then_block, .. } = &mut mode.stmts[13] else {
        panic!("success arm")
    };
    then_block.stmts.swap(0, 1);
    assert!(!f.matches(&stale) && !d.matches(&stale));
}
