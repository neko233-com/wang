use super::*;

const RETAINED: &str = include_str!("../../../../../tests/support/typed_unit_graph.wang.txt");
const GATED: &str = include_str!("../../../../../tests/support/typed_unit_graph_workers.wang.txt");

fn valid(p: &CheckedProject, key: &str) -> bool {
    let plan = p.continuation(key).unwrap();
    plan.unit_await
        .as_ref()
        .unwrap()
        .matches(p, &p.functions[key], plan)
}

#[test]
fn unit_select_graph_rejects_swapped_history_with_the_same_packed_words() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    for (source, name) in [(RETAINED, "chain"), (GATED, "graph")] {
        let p = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap();
        let key = format!("m{}::{name}", p.entry);
        let old = p.continuation(&key).unwrap();
        assert!(valid(&p, &key));
        let mutations: &[fn(&mut ContinuationPlan)] = &[
            |q| {
                let ResumeEdge::Select {
                    on_true, on_false, ..
                } = &mut q.sites[3].edge
                else {
                    panic!()
                };
                std::mem::swap(on_true, on_false);
            },
            |q| q.unit_graph.as_deref_mut().unwrap().choices.swap(0, 1),
            |q| {
                let choice = &mut q.unit_graph.as_deref_mut().unwrap().choices[1];
                std::mem::swap(&mut choice.on_true, &mut choice.on_false);
            },
            |q| {
                let choices = &mut q.unit_graph.as_deref_mut().unwrap().choices;
                choices[1].condition = choices[0].condition;
            },
            |q| q.unit_graph.as_deref_mut().unwrap().messages.clear(),
            |q| q.unit_graph = None,
            |q| q.sites[4].region = q.sites[1].region,
            |q| q.sites[3].range.start += 1,
            |q| q.sites[3].new_spill_mask = 0,
            |q| q.sites[4].incoming_mask = q.sites[1].incoming_mask,
            |q| q.sites[6].writeback_mask = 1,
            |q| q.spills.swap(0, 1),
            |q| q.unit_tail.swap(0, 3),
            |q| q.unit_tail[2].operand = q.unit_await.as_ref().unwrap().operand,
        ];
        for (i, mutate) in mutations.iter().enumerate() {
            let mut changed = (*p).clone();
            let plan = changed.resumable_tasks.get_mut(&key).unwrap();
            mutate(plan);
            assert_eq!(plan.packed_edges(), old.packed_edges());
            assert_eq!(plan.packed_targets(), old.packed_targets());
            assert!(!valid(&changed, &key), "accepted {name} mutation {i}");
        }
        for helper in if name == "chain" {
            &["must", "predicate"][..]
        } else {
            &["must", "choose_first", "choose_second"][..]
        } {
            let mut changed = (*p).clone();
            changed
                .fallible_task_functions
                .remove(&format!("m{}::{helper}", p.entry));
            assert!(!valid(&changed, &key));
        }
    }
}

#[test]
fn unit_select_graph_authenticates_repeated_epochs_and_fresh_effects() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    let p = crate::driver::build_sources("main.wang", &[("main.wang".into(), RETAINED.into())])
        .unwrap();
    let key = format!("m{}::chain", p.entry);
    let old = p.continuation(&key).unwrap();
    let proof = old.unit_graph.as_deref().unwrap();
    for mutate in [
        (|q: &mut ContinuationPlan| q.spills.swap(1, 4)) as fn(&mut ContinuationPlan),
        |q| q.sites[6].outgoing_mask = 63,
        |q| q.unit_tail.swap(5, 6),
        |q| q.unit_graph.as_deref_mut().unwrap().fence = None,
    ] {
        let mut changed = (*p).clone();
        mutate(changed.resumable_tasks.get_mut(&key).unwrap());
        assert!(!valid(&changed, &key));
    }
    for id in [
        proof.choices[0].condition,
        proof.choices[1].condition,
        proof.choices[1].on_false.await_id,
        proof.finish.ids[1],
        *proof.finish.ids.last().unwrap(),
    ] {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = Res::Global {
            module: p.entry,
            name: "stale".into(),
        };
        assert!(!valid(&changed, &key));
    }

    let mut changed = (*p).clone();
    let body = changed
        .functions
        .get_mut(&key)
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let Stmt::If { cond, .. } = &mut body.stmts[9] else {
        panic!()
    };
    let ExprKind::Call { args, .. } = &mut cond.kind else {
        panic!()
    };
    let ExprKind::Unary { expr, .. } = &mut args[0].kind else {
        panic!()
    };
    expr.kind = ExprKind::Ident("a".into());
    assert!(!valid(&changed, &key));

    // A different constant in a freshly edited helper cannot be hidden
    // behind the unchanged expression IDs of an old checked program.
    let mut changed = (*p).clone();
    let helper = changed
        .functions
        .get_mut(&format!("m{}::predicate", p.entry))
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let Stmt::If { then_block, .. } = &mut helper.stmts[1] else {
        panic!()
    };
    let Stmt::Expr(panic) = &mut then_block.stmts[0] else {
        panic!()
    };
    let ExprKind::Call { args, .. } = &mut panic.kind else {
        panic!()
    };
    args[0].kind = ExprKind::Str(vec![StrSeg::Text("another error".into())]);
    assert!(!valid(&changed, &key));
}
