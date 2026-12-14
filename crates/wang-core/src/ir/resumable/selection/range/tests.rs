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

const BYTE_RANGE: &str =
    include_str!("../../../../../tests/support/typed_unit_accumulator.wang.txt");
const SIGNED_RANGE: &str =
    include_str!("../../../../../tests/support/typed_unit_loop_workers.wang.txt");

#[test]
fn unit_range_store_a_descriptor_does_not_grant_frame_write_permission() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    let plain =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), GUARDED.into())]).unwrap();
    let read_only = plain
        .continuation(&format!("m{}::work", plain.entry))
        .unwrap();
    for (src, name, slot) in [(BYTE_RANGE, "tally", 3), (SIGNED_RANGE, "counted", 2)] {
        let p =
            crate::driver::build_sources("main.wang", &[("main.wang".into(), src.into())]).unwrap();
        let key = format!("m{}::{name}", p.entry);
        assert!(valid(&p, &key));
        let plan = p.continuation(&key).unwrap();
        assert!(plan.is_unit_accumulator() && plan.is_guarded_unit_range());
        if src == BYTE_RANGE {
            assert_eq!(plan.packed_targets(), read_only.packed_targets());
            assert_eq!(plan.packed_edges(), read_only.packed_edges());
        }
        for i in 0..16 {
            let mut changed = (*p).clone();
            let q = changed.resumable_tasks.get_mut(&key).unwrap();
            let certificate = q.unit_range.as_deref_mut().unwrap();
            let Effects::Accumulated(proof) = &mut certificate.effects else {
                panic!()
            };
            match i {
                0 => q.sites[0].writeback_mask = 1 << slot,
                1 => q.sites[1].writeback_mask = 0,
                2 => q.sites[1].writeback_mask |= 2,
                3 => q.sites[1].new_spill_mask = 1 << slot,
                4 => q.sites[2].writeback_mask = 1 << slot,
                5 => q.spills[slot].mutable = false,
                6 => q.spills[slot].ty = INT,
                7 => q.spills[1].mutable = true,
                8 => q.counted_loop.as_mut().unwrap().break_at = Some(3),
                9 => proof.condition ^= 1,
                10 => proof.writes[0].declaration ^= 1,
                11 => proof.writes[0].rhs ^= 1,
                12 => proof.writes[0].update = crate::ir::Update::Set,
                13 => proof.writes[0].target ^= 1,
                14 => proof.writes.clear(),
                _ => certificate.effects = read_only.unit_range.as_deref().unwrap().effects.clone(),
            }
            assert_eq!(q.packed_targets(), plan.packed_targets());
            assert_eq!(q.packed_edges(), plan.packed_edges());
            assert!(!valid(&changed, &key), "accepted {name} fault {i}");
        }
    }
}

#[test]
fn unit_range_store_rechecks_exact_store_operands_and_helper_closure() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    let p = crate::driver::build_sources("main.wang", &[("main.wang".into(), BYTE_RANGE.into())])
        .unwrap();
    let key = format!("m{}::tally", p.entry);
    let plan = p.continuation(&key).unwrap();
    let proof = plan.unit_range.as_deref().unwrap();
    let Effects::Accumulated(updates) = &proof.effects else {
        panic!()
    };
    assert_eq!(updates.target, proof.id);
    assert_eq!(updates.writes.len(), 4);
    let mut unique = std::collections::BTreeSet::new();
    for w in &updates.writes {
        assert_eq!(w.declaration, proof.root_value);
        for id in [w.target, w.rhs] {
            assert!(unique.insert(id));
            let mut changed = (*p).clone();
            changed.resolutions[id as usize] = Res::Global {
                module: p.entry,
                name: "other".into(),
            };
            assert!(
                !valid(&changed, &key),
                "invalid destination or missing RHS {id}"
            );
            let mut changed = (*p).clone();
            changed.types[id as usize] = INT;
            assert!(!valid(&changed, &key), "wrong checked scalar width {id}");
        }
    }
    for helper in ["initial", "delta", "advance", "divisor", "stop", "must"] {
        let mut changed = (*p).clone();
        assert!(changed
            .fallible_task_functions
            .remove(&format!("m{}::{helper}", p.entry)));
        assert!(
            !valid(&changed, &key),
            "helper without an unwind route: {helper}"
        );
    }

    // Same ExprIds and descriptors, but source is no longer the body
    // that was lowered and checked. No stale executable may be reinstalled.
    for i in 0..4 {
        let mut changed = (*p).clone();
        if i == 3 {
            let f = changed
                .functions
                .get_mut(&format!("m{}::initial", p.entry))
                .unwrap();
            let Stmt::Return {
                value: Some(seed), ..
            } = &mut f.body.as_mut().unwrap().stmts[0]
            else {
                panic!()
            };
            seed.kind = ExprKind::Int(249);
        } else {
            let f = changed.functions.get_mut(&key).unwrap();
            let Stmt::For { body, .. } = &mut f.body.as_mut().unwrap().stmts[4] else {
                panic!()
            };
            match i {
                0 => body.stmts.swap(4, 8), // same Add instruction, different IDs
                1 => body.stmts.swap(5, 6), // divide may now fail before advance
                _ => {
                    let Stmt::Assign { op, .. } = &mut body.stmts[6] else {
                        panic!()
                    };
                    *op = crate::ast::AssignOp::Add;
                }
            }
        }
        assert!(!valid(&changed, &key), "accepted stale arithmetic flow {i}");
    }
}

const PARITY: &str =
    include_str!("../../../../../tests/support/typed_unit_alternating_workers.wang.txt");

#[test]
fn unit_range_parity_rechecks_the_observed_operand_at_pc_two_not_each_arm() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), PARITY.into())]).unwrap();
    let key = format!("m{}::alternate", p.entry);
    let f = &p.functions[&key];
    let plan = p.continuation(&key).unwrap();
    let body = executable_body(&p, f).unwrap().unwrap();
    assert!(valid(&p, &key));
    let [first, step, last] = &plan.sites[..] else {
        panic!()
    };
    for site in &plan.sites {
        let (_, wait) = binding(site.instructions(body).unwrap().first().unwrap()).unwrap();
        let ExprKind::Await(operand) = &wait.kind else {
            panic!()
        };
        for other in &plan.sites {
            assert_eq!(
                plan.unit_operand_matches(other.pc, f, operand),
                other.pc == site.pc
            );
        }
    }
    let (_, wait) = binding(step.instructions(body).unwrap().first().unwrap()).unwrap();
    let ExprKind::Await(operand) = &wait.kind else {
        panic!()
    };
    let ExprKind::Match { subject, arms } = &operand.kind else {
        panic!()
    };
    assert_eq!(
        ContinuationPlan::unit_selector_candidate(f),
        Some(operand.id)
    );
    for arm in arms {
        assert!(!plan.unit_operand_matches(step.pc, f, &arm.result));
    }
    for budget in 0..4 {
        assert_eq!(plan.select_task_slot(first.pc, budget), Some(0));
        assert_eq!(
            plan.select_task_slot(step.pc, budget),
            Some([2, 1, 2, 1][budget as usize])
        );
        assert_eq!(plan.select_task_slot(last.pc, budget), Some(3));
    }
    for budget in [-1, 4, i64::MAX] {
        assert_eq!(plan.select_task_slot(step.pc, budget), None);
    }
    for mutation in 0..6 {
        let mut changed = operand.as_ref().clone();
        let ExprKind::Match { subject, arms } = &mut changed.kind else {
            panic!()
        };
        match mutation {
            0 => changed.id ^= 1,
            1 => subject.id ^= 1,
            2 => arms.swap(0, 1),
            3 => arms[0].result.id ^= 1,
            4 => arms[1].result.kind = ExprKind::Ident(f.params[1].0.clone()),
            _ => {
                let ExprKind::Binary { left, .. } = &mut subject.kind else {
                    panic!()
                };
                let ExprKind::Binary { right, .. } = &mut left.kind else {
                    panic!()
                };
                right.kind = ExprKind::Int(3);
            }
        }
        assert!(
            !plan.unit_operand_matches(step.pc, f, &changed),
            "accepted operand {mutation}"
        );
    }
    for id in [operand.id, subject.id, arms[0].result.id, arms[1].result.id] {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = Res::Global {
            module: p.entry,
            name: "unrelated".into(),
        };
        assert!(!valid(&changed, &key), "unproved operand {id}");
    }
}

#[test]
fn unit_range_parity_never_authorizes_by_compact_selector_bits_alone() {
    if !crate::ir::TYPED_ASYNC_ENABLED {
        return;
    }
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), PARITY.into())]).unwrap();
    let key = format!("m{}::alternate", p.entry);
    let plan = p.continuation(&key).unwrap();
    assert!(valid(&p, &key));
    assert!(plan.is_unit_accumulator() && !plan.is_guarded_unit_range());
    let mutations: &[fn(&mut ContinuationPlan)] = &[
        // The legacy parity encoding elides the schedule. A fabricated
        // empty mask aliases the packed selector but is never parity.
        |q| q.sites[1].alternate_task.as_mut().unwrap().iterations = 0,
        |q| q.sites[1].alternate_task.as_mut().unwrap().iterations = 3,
        |q| q.sites[1].alternate_task.as_mut().unwrap().slot = 1,
        |q| q.sites[1].alternate_task = None,
        |q| q.sites[1].task_slot = 2,
        |q| q.sites[2].task_slot = 2,
        |q| q.sites[1].writeback_mask = 2,
        |q| q.sites[0].writeback_mask = 4,
        |q| q.sites[1].outgoing_mask = 7,
        |q| q.sites[1].range.end -= 1,
        |q| q.counted_loop.as_mut().unwrap().break_at = Some(3),
        |q| q.spills[2].ty = INT,
        |q| q.unit_tail[0].binding = "right".into(),
        |q| q.unit_tail[0].operand ^= 1,
        |q| q.unit_range.as_deref_mut().unwrap().index_use ^= 1,
    ];
    for (i, mutate) in mutations.iter().enumerate() {
        let mut changed = (*p).clone();
        let q = changed.resumable_tasks.get_mut(&key).unwrap();
        mutate(q);
        if i == 0 {
            assert_eq!(q.packed_targets(), plan.packed_targets());
        }
        assert!(!valid(&changed, &key), "accepted selector mutation {i}");
    }
    for helper in ["score", "mark_next", "must"] {
        let mut changed = (*p).clone();
        assert!(changed
            .fallible_task_functions
            .remove(&format!("m{}::{helper}", p.entry)));
        assert!(!valid(&changed, &key), "missing failure route for {helper}");
    }
    for i in 0..3 {
        let mut changed = (*p).clone();
        let worker = changed.functions.get_mut(&key).unwrap();
        let Stmt::For { body, .. } = &mut worker.body.as_mut().unwrap().stmts[5] else {
            panic!()
        };
        match i {
            0 => body.stmts.swap(4, 5),
            1 => {
                let Stmt::Assign { op, .. } = &mut body.stmts[3] else {
                    panic!()
                };
                *op = crate::ast::AssignOp::Sub;
            }
            _ => {
                let Stmt::Let { init, .. } = &mut body.stmts[0] else {
                    panic!()
                };
                let ExprKind::Await(operand) = &mut init.kind else {
                    panic!()
                };
                let ExprKind::Match { arms, .. } = &mut operand.kind else {
                    panic!()
                };
                arms[1].result.id ^= 1;
            }
        }
        assert!(!valid(&changed, &key), "stale lowered body {i}");
    }
}
