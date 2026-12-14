use super::*;

const COUNTED: &str = include_str!("../../../../../tests/support/typed_unit_counted_loop.wang.txt");
const GUARDED: &str =
    include_str!("../../../../../tests/support/typed_unit_guarded_break.wang.txt");

fn valid(p: &CheckedProject, key: &str) -> bool {
    let plan = p.continuation(key).unwrap();
    plan.unit_await
        .as_ref()
        .unwrap()
        .matches(p, &p.functions[key], plan)
}

#[test]
fn unit_range_equal_descriptor_is_not_a_different_repeat_or_a_break_permit() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    // Equal trip counts make the persisted selectors and edges identical.
    let shorter = COUNTED.replace("0..8", "0..4");
    for (src, name, helper) in [
        (shorter.as_str(), "counted", "observe"),
        (GUARDED, "work", "should_break"),
    ] {
        let p =
            crate::driver::build_sources("main.wang", &[("main.wang".into(), src.into())]).unwrap();
        let key = format!("m{}::{name}", p.entry);
        assert!(valid(&p, &key));
        let plan = p.continuation(&key).unwrap();
        assert_eq!(
            (plan.packed_targets(), plan.packed_edges()),
            (0x470024, 0x602)
        );
        assert_eq!(plan.is_guarded_unit_range(), src == GUARDED);
        let proof = plan.unit_range.as_deref().unwrap();
        let changes: &[fn(&mut ContinuationPlan)] = &[
            |q| q.unit_range = None,
            |q| q.unit_range.as_deref_mut().unwrap().bounds.swap(0, 1),
            |q| q.unit_range.as_deref_mut().unwrap().declarations.swap(1, 2),
            |q| q.unit_range.as_deref_mut().unwrap().index_use ^= 1,
            |q| {
                let Effects::Observed { fault, .. } =
                    &mut q.unit_range.as_deref_mut().unwrap().effects
                else {
                    panic!()
                };
                fault.1 += 1;
            },
            |q| q.unit_range.as_deref_mut().unwrap().messages.clear(),
            |q| q.unit_range.as_deref_mut().unwrap().stages.swap(0, 1),
            |q| q.counted_loop.as_mut().unwrap().break_at = Some(2),
            |q| q.counted_loop.as_mut().unwrap().slot = 3,
            |q| q.counted_loop.as_mut().unwrap().initializer = q.sites[1].pc,
            |q| q.sites[1].region = ResumeRegion::ROOT,
            |q| q.sites[1].incoming_mask = 14,
            |q| q.sites[1].new_spill_mask = 1,
            |q| q.sites[1].outgoing_mask = 15,
            |q| q.sites[1].writeback_mask = 8,
            |q| q.sites[2].incoming_mask = 15,
            |q| q.sites[1].range.start += 1,
            |q| q.spills.swap(0, 3),
            |q| q.spills[3].mutable = true,
            |q| q.unit_tail.swap(0, 1),
            |q| q.unit_tail[0].operand = q.unit_await.as_ref().unwrap().operand,
        ];
        for (i, change) in changes.iter().enumerate() {
            let mut changed = (*p).clone();
            let q = changed.resumable_tasks.get_mut(&key).unwrap();
            change(q);
            assert_eq!(q.packed_edges(), plan.packed_edges());
            assert_eq!(q.packed_targets(), plan.packed_targets());
            assert!(!valid(&changed, &key), "accepted {name} mutation {i}");
        }
        let mut changed = (*p).clone();
        let q = changed.resumable_tasks.get_mut(&key).unwrap();
        let cert = q.unit_range.as_deref_mut().unwrap();
        let control = q.counted_loop.as_mut().unwrap();
        let Effects::Observed { exit, .. } = &mut cert.effects else {
            panic!()
        };
        if src == GUARDED {
            *exit = Exit::Exhaust;
            control.break_at = None;
        } else {
            *exit = Exit::Guarded {
                condition: proof.root_value,
                target: proof.id,
                step_offset: 1,
                exit_offset: 2,
            };
            control.break_at = Some(3);
        }
        assert!(!valid(&changed, &key));
        for id in [
            proof.bounds[0],
            proof.bounds[1],
            proof.root_value,
            proof.index_use,
        ] {
            let mut changed = (*p).clone();
            changed.resolutions[id as usize] = Res::Global {
                module: p.entry,
                name: "stale".into(),
            };
            assert!(!valid(&changed, &key));
        }
        for called in [helper, "must"] {
            let mut changed = (*p).clone();
            assert!(changed
                .fallible_task_functions
                .remove(&format!("m{}::{called}", p.entry)));
            assert!(!valid(&changed, &key));
        }
    }
}

#[test]
fn unit_range_rechecks_changed_literals_and_transfer_in_fresh_source() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), GUARDED.into())]).unwrap();
    let key = format!("m{}::work", p.entry);
    assert!(valid(&p, &key));
    for variant in 0..4 {
        let mut q = (*p).clone();
        let function = q.functions.get_mut(&key).unwrap();
        let Stmt::For { end, body, .. } = &mut function.body.as_mut().unwrap().stmts[4] else {
            panic!()
        };
        match variant {
            0 => end.kind = ExprKind::Int(5),
            1 => {
                let Stmt::If { then_block, .. } = &mut body.stmts[3] else {
                    panic!()
                };
                then_block.stmts[0] = Stmt::Continue(Default::default());
            }
            2 => {
                let Stmt::Expr(call) = &mut body.stmts[4] else {
                    panic!()
                };
                let ExprKind::Call { args, .. } = &mut call.kind else {
                    panic!()
                };
                let ExprKind::Binary { left, .. } = &mut args[0].kind else {
                    panic!()
                };
                left.kind = ExprKind::Int(400);
            }
            _ => {
                let helper = q
                    .functions
                    .get_mut(&format!("m{}::should_break", p.entry))
                    .unwrap();
                let Stmt::If { cond, .. } = &mut helper.body.as_mut().unwrap().stmts[1] else {
                    panic!()
                };
                let ExprKind::Binary { right, .. } = &mut cond.kind else {
                    panic!()
                };
                let ExprKind::Binary { right, .. } = &mut right.kind else {
                    panic!()
                };
                right.kind = ExprKind::Int(2);
            }
        }
        assert!(!valid(&q, &key), "stale input {variant}");
    }
}
