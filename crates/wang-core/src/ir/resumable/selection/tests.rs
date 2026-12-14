use super::*;

const ARC: &str = include_str!("../../../../tests/support/typed_unit_branch.wang.txt");
const TASKS: &str = include_str!("../../../../tests/support/typed_unit_branch_workers.wang.txt");

fn valid(p: &CheckedProject, key: &str) -> bool {
    let plan = p.continuation(key).unwrap();
    plan.unit_await
        .as_ref()
        .unwrap()
        .matches(p, &p.functions[key], plan)
}

#[test]
fn unit_select_diamond_rejects_wrong_truth_even_when_edges_are_identical() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    for (source, name) in [(ARC, "run"), (TASKS, "branch")] {
        let p = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap();
        let key = format!("m{}::{name}", p.entry);
        assert!(valid(&p, &key));
        let old = p.continuation(&key).unwrap();
        let mutations: &[fn(&mut ContinuationPlan)] = &[
            |plan| {
                let ResumeEdge::Select {
                    on_true, on_false, ..
                } = &mut plan.sites[0].edge
                else {
                    panic!()
                };
                std::mem::swap(on_true, on_false);
            },
            |plan| {
                let ResumeEdge::Select { branch, .. } = &mut plan.sites[0].edge else {
                    panic!()
                };
                *branch += 1;
            },
            |plan| {
                let proof = plan.unit_select.as_deref_mut().unwrap();
                std::mem::swap(&mut proof.on_true, &mut proof.on_false);
            },
            |plan| plan.unit_select.as_deref_mut().unwrap().condition = plan.sites[0].await_id,
            |plan| {
                plan.unit_select
                    .as_deref_mut()
                    .unwrap()
                    .on_true
                    .effects
                    .ids
                    .reverse()
            },
            |plan| plan.unit_select = None,
            |plan| plan.unit_tail.swap(0, 1),
            |plan| plan.unit_tail[1].operand = plan.unit_tail[0].operand,
            |plan| plan.sites[1].region = plan.sites[2].region,
            |plan| plan.sites[2].range.end -= 1,
            |plan| plan.sites[3].range.start -= 1,
            |plan| plan.sites[1].incoming_mask = 0,
            |plan| plan.sites[2].new_spill_mask = 1,
            |plan| plan.sites[2].writeback_mask = 1,
            |plan| plan.sites[3].outgoing_mask = 0,
            |plan| plan.spills[0].region = plan.sites[1].region,
            |plan| plan.spills[0].mutable = true,
        ];
        for (index, mutate) in mutations.iter().enumerate() {
            let mut changed = (*p).clone();
            let plan = changed.resumable_tasks.get_mut(&key).unwrap();
            mutate(plan);
            assert_eq!(plan.packed_edges(), old.packed_edges());
            assert_eq!(plan.packed_targets(), old.packed_targets());
            assert!(!valid(&changed, &key), "accepted mutation {index}");
        }
    }
}

#[test]
fn unit_select_diamond_reproves_fresh_condition_helper_and_arm_resolution() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    let p = crate::driver::build_sources("main.wang", &[("main.wang".into(), ARC.into())]).unwrap();
    let key = format!("m{}::run", p.entry);
    let plan = p.continuation(&key).unwrap();
    let proof = plan.unit_select.as_deref().unwrap();
    let body = executable_body(&p, &p.functions[&key]).unwrap().unwrap();
    let condition = plan.sites[0].condition(body, proof.branch).unwrap();
    let ExprKind::Call { args, .. } = &condition.kind else {
        panic!()
    };
    assert_eq!(condition.id, proof.condition);
    for id in [
        condition.id,
        args[0].id,
        args[1].id,
        proof.on_true.await_id,
        proof.on_false.await_id,
        proof.merge.ids[1],
        *proof.on_true.effects.ids.iter().rev().nth(1).unwrap(),
    ] {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = Res::Global {
            module: p.entry,
            name: "other".into(),
        };
        assert!(!valid(&changed, &key), "accepted stale expression {id}");
    }
    for helper in ["choose", "must", "check_arm"] {
        let mut changed = (*p).clone();
        changed
            .fallible_task_functions
            .remove(&format!("m{}::{helper}", p.entry));
        assert!(!valid(&changed, &key));
    }
    let mut reversed = (*p).clone();
    let fresh = reversed
        .functions
        .get_mut(&key)
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let Stmt::If {
        then_block,
        else_block: Some(other),
        ..
    } = &mut fresh.stmts[proof.branch]
    else {
        panic!()
    };
    std::mem::swap(then_block, other);
    assert!(!valid(&reversed, &key));

    // Keep the same helper expression ID while changing the source-local
    // operand. A cache-only check would silently run the earlier selector.
    let mut changed = (*p).clone();
    let fresh = changed
        .functions
        .get_mut(&key)
        .unwrap()
        .body
        .as_mut()
        .unwrap();
    let Stmt::If { cond, .. } = &mut fresh.stmts[proof.branch] else {
        panic!()
    };
    let ExprKind::Call { args, .. } = &mut cond.kind else {
        panic!()
    };
    args[0].kind = ExprKind::Ident("outer".into());
    assert!(!valid(&changed, &key));
}
