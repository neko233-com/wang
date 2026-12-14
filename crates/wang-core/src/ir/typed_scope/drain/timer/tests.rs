use super::*;
const SOURCE: &str = include_str!("../../../../../tests/support/typed_unit_task_after_ms.wang.txt");
const DYNAMIC: &str =
    include_str!("../../../../../tests/support/typed_unit_task_after_ms_dynamic.wang.txt");

#[test]
fn unit_external_timer_rechecks_cache_receipts_and_unwind_ownership() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let key = format!("m{}::deadline_success", p.entry);
    let s = p.async_timer_observer_for(&key).unwrap();
    assert!(s.matches(&p));
    let [first, last] = &s.windows[..] else {
        panic!()
    };
    assert!(!first.discarded && last.discarded);
    for window in [first, last] {
        for id in [window.producer, window.start.id, window.start.args[0]] {
            let mut stale = (*p).clone();
            stale.resolutions[id as usize] = Res::Global {
                module: p.entry,
                name: "stale".into(),
            };
            assert!(!s.matches(&stale), "stale resolution {id}");
        }
    }
    for i in 0..5 {
        let mut changed = (*p).clone();
        let proof = changed.async_timer_observers.get_mut(&key).unwrap();
        match i {
            0 => proof.windows[0].discarded = true,
            1 => proof.windows[0].producer = last.producer,
            2 => proof.windows[0].start.args[0] = last.start.args[0],
            3 => proof.windows.swap(0, 1),
            _ => proof.windows[0].start.id = last.start.id,
        }
        assert!(
            !changed
                .async_timer_observer_for(&key)
                .unwrap()
                .matches(&changed),
            "stale receipt {i}"
        );
    }
    let mut broken = (*p).clone();
    assert!(broken
        .fallible_task_functions
        .remove(&format!("m{}::must", p.entry)));
    assert!(!s.matches(&broken));
    let mut missing = (*p).clone();
    missing.async_timer_observers.clear();
    let plan = p.continuation(&key).unwrap();
    assert!(!plan
        .unit_await
        .as_ref()
        .unwrap()
        .matches(&missing, &missing.functions[&key], plan));
}

#[test]
fn unit_external_timer_compares_source_with_cached_delay_and_duration_helper() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (source, name) in [(SOURCE, "deadline_success"), (DYNAMIC, "observe_failure")] {
        let p = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap();
        let key = format!("m{}::{name}", p.entry);
        let s = p.async_timer_observer_for(&key).unwrap();
        let origin = s.windows[0].producer;
        let main = p.main_key().unwrap();
        let mut changed = (*p).clone();
        let body = changed
            .functions
            .get_mut(&main)
            .unwrap()
            .body
            .as_mut()
            .unwrap();
        let producer = body
            .stmts
            .iter_mut()
            .find_map(|stmt| match stmt {
                Stmt::Let { init, .. } if init.id == origin => Some(init),
                _ => None,
            })
            .unwrap();
        let ExprKind::Call { args, .. } = &mut producer.kind else {
            panic!()
        };
        // Keep the same expression IDs. Either a new valid literal or
        // bypassing the once-evaluated call must invalidate this certificate.
        args[0].kind = ExprKind::Int(41);
        assert!(!s.matches(&changed));
        if source == DYNAMIC {
            let mut changed = (*p).clone();
            changed
                .functions
                .get_mut(&format!("m{}::computed", p.entry))
                .unwrap()
                .body
                .as_mut()
                .unwrap()
                .stmts
                .swap(0, 1);
            assert!(!s.matches(&changed));
            let mut changed = (*p).clone();
            let root = changed
                .functions
                .get_mut(&main)
                .unwrap()
                .body
                .as_mut()
                .unwrap();
            let index = root
                .stmts
                .iter()
                .position(|stmt| matches!(stmt,Stmt::Let{init,..} if init.id==origin))
                .unwrap();
            root.stmts.swap(index + 1, index + 2);
            assert!(!s.matches(&changed));
        }
    }
}
