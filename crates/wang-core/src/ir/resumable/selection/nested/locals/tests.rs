use super::*;

const RETAINED: &str =
    include_str!("../../../../../../tests/support/typed_unit_nested_graph.wang.txt");
const GATED: &str =
    include_str!("../../../../../../tests/support/typed_unit_nested_workers.wang.txt");

fn valid(p: &CheckedProject, key: &str) -> bool {
    let plan = p.continuation(key).unwrap();
    plan.unit_await
        .as_ref()
        .unwrap()
        .matches(p, &p.functions[key], plan)
}

#[test]
fn unit_select_nested_resolves_before_shadow_and_restores_the_exact_outer_initializer() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    let p = crate::driver::build_sources("main.wang", &[("main.wang".into(), RETAINED.into())])
        .unwrap();
    let key = format!("m{}::nested", p.entry);
    let plan = p.continuation(&key).unwrap();
    let book = &plan.unit_nested.as_deref().unwrap().locals;
    let definitions = book
        .locals
        .iter()
        .filter(|v| v.name == "value")
        .collect::<Vec<_>>();
    let [root, outer, inner] = definitions.as_slice() else {
        panic!()
    };
    let ids = [root.init, outer.init, inner.init];
    assert_eq!(ids.into_iter().collect::<BTreeSet<_>>().len(), 3);
    for (i, v) in definitions.iter().enumerate() {
        assert_eq!(v.region.depth(), i);
        assert_eq!(v.pc.number(), i + 1);
    }
    assert_eq!(book.spill_sources[2], root.init);
    assert_eq!(book.spill_sources[4], outer.init);
    assert!(!book.spill_sources.contains(&inner.init));
    for local in book.locals.iter().filter(|v| {
        matches!(v.name.as_str(), "ephemeral" | "scoped") || v.name.starts_with("outcome_")
    }) {
        assert!(!book.spill_sources.contains(&local.init));
    }
    let origins = book
        .reads
        .iter()
        .filter_map(|(_, source)| ids.iter().position(|id| source == &Origin::Init(*id)))
        .collect::<Vec<_>>();
    // PC2's RHS still sees root. PC3's RHS sees PC2. PC4 and PC5
    // must not inherit PC3, and PC8 must not inherit PC2.
    assert_eq!(origins, [0, 0, 1, 2, 1, 1, 1, 0, 0]);
    let mut changed = (*p).clone();
    let book = &mut changed
        .resumable_tasks
        .get_mut(&key)
        .unwrap()
        .unit_nested
        .as_deref_mut()
        .unwrap()
        .locals;
    let read = book
        .reads
        .iter_mut()
        .find(|(_, v)| *v == Origin::Init(inner.init))
        .unwrap();
    read.1 = Origin::Init(outer.init);
    assert!(!valid(&changed, &key));
    for change in [
        (|q: &mut ContinuationPlan| q.spills.swap(2, 4)) as fn(&mut ContinuationPlan),
        |q| {
            q.unit_nested
                .as_deref_mut()
                .unwrap()
                .locals
                .spill_sources
                .swap(2, 4)
        },
        |q| q.sites[6].new_spill_mask = 8,
        |q| q.sites[7].incoming_mask = 127,
        |q| q.sites[4].outgoing_mask = 5,
    ] {
        let mut changed = (*p).clone();
        change(changed.resumable_tasks.get_mut(&key).unwrap());
        assert!(!valid(&changed, &key));
    }
}

#[test]
fn unit_select_nested_rejects_flattened_or_reordered_matching_packed_words() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    for src in [RETAINED, GATED] {
        let p =
            crate::driver::build_sources("main.wang", &[("main.wang".into(), src.into())]).unwrap();
        let key = format!("m{}::nested", p.entry);
        let plan = p.continuation(&key).unwrap();
        assert!(valid(&p, &key));
        let mutations: &[fn(&mut ContinuationPlan)] = &[
            |q| {
                let ResumeEdge::Select {
                    on_true, on_false, ..
                } = &mut q.sites[1].edge
                else {
                    panic!()
                };
                std::mem::swap(on_true, on_false);
            },
            |q| q.sites[1].region = ResumeRegion::ROOT,
            |q| q.sites[3].region = q.sites[2].region,
            |q| q.sites[4].region = q.sites[5].region,
            |q| q.sites[4].range.start += 1,
            |q| q.sites[4].outgoing_mask = q.sites[4].incoming_mask,
            |q| q.sites[4].writeback_mask = 1,
            |q| q.unit_nested.as_deref_mut().unwrap().choices.swap(0, 1),
            |q| q.unit_nested.as_deref_mut().unwrap().traces.swap(2, 3),
            |q| q.unit_nested.as_deref_mut().unwrap().messages.clear(),
            |q| q.unit_nested = None,
            |q| q.unit_tail.swap(1, 2),
            |q| q.unit_tail[2].operand = q.unit_await.as_ref().unwrap().operand,
        ];
        for (index, mutate) in mutations.iter().enumerate() {
            let mut changed = (*p).clone();
            let q = changed.resumable_tasks.get_mut(&key).unwrap();
            mutate(q);
            assert_eq!(q.packed_edges(), plan.packed_edges());
            assert_eq!(q.packed_targets(), plan.packed_targets());
            assert!(!valid(&changed, &key), "mutation {index}");
        }
        for (_, id, _) in plan.unit_nested.as_deref().unwrap().choices {
            let mut changed = (*p).clone();
            changed.resolutions[id as usize] = Res::None;
            assert!(!valid(&changed, &key));
        }
        for helper in if src == RETAINED {
            &["decide", "must", "use_inner"][..]
        } else {
            &["decide", "must"][..]
        } {
            let mut changed = (*p).clone();
            assert!(changed
                .fallible_task_functions
                .remove(&format!("m{}::{helper}", p.entry)));
            assert!(!valid(&changed, &key));
        }
        // The same expression IDs with a stale condition cannot reuse a
        // pre-lowered body where the authentic phase marker remains.
        let mut changed = (*p).clone();
        let f = changed.functions.get_mut(&key).unwrap();
        let Stmt::If { then_block, .. } =
            &mut f.body.as_mut().unwrap().stmts[if src == RETAINED { 4 } else { 2 }]
        else {
            panic!()
        };
        let Stmt::If { cond, .. } = &mut then_block.stmts[if src == RETAINED { 4 } else { 3 }]
        else {
            panic!()
        };
        let ExprKind::Call { args, .. } = &mut cond.kind else {
            panic!()
        };
        args[1].kind = ExprKind::Int(1);
        assert!(!valid(&changed, &key));
    }
}
