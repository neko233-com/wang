//! Checker-only: the four actual gate workers must not start in this group.
use super::{check, reject_select};
use wang_core::{
    ast::{BinOp, ExprId, ExprKind},
    checker::Res,
    ir::{executable_body, Inputs, ResumeEdge, ResumeSlot, Statement, Update, TYPED_ASYNC_ENABLED},
    types::IntTy,
    Type,
};

const SOURCE: &str = include_str!("typed_unit_alternating_workers.wang.txt");

#[test]
fn unit_range_parity_binds_one_match_to_the_whole_repeated_pc() {
    let checked = check(SOURCE);
    if !TYPED_ASYNC_ENABLED {
        assert!(checked.is_err(), "no synchronous fallback for a Task match");
        return;
    }
    let p = checked.unwrap();
    let key = format!("m{}::alternate", p.entry);
    let worker = &p.functions[&key];
    let plan = p.continuation(&key).unwrap();
    let body = executable_body(&p, worker).unwrap().unwrap();
    assert!(plan.unit_await.as_ref().unwrap().matches(&p, worker, plan));
    assert_eq!(plan.slots, [ResumeSlot::Task; 4]);
    assert_eq!(
        (plan.packed_targets(), plan.packed_edges()),
        (0x224f0034, 0x602)
    );
    let [first, step, last] = &plan.sites[..] else {
        panic!()
    };
    assert_eq!(first.edge, ResumeEdge::Jump(step.pc));
    assert_eq!(
        step.edge,
        ResumeEdge::Repeat {
            again: step.pc,
            exit: last.pc
        }
    );
    assert_eq!(last.edge, ResumeEdge::Stop);
    let control = plan.counted_loop.as_ref().unwrap();
    assert_eq!(
        (
            control.initializer,
            control.slot,
            control.trips,
            control.break_at
        ),
        (first.pc, 0, 4, None)
    );
    assert!(first.alternate_task.is_none() && last.alternate_task.is_none());
    let other = step.alternate_task.unwrap();
    assert_eq!((other.slot, other.iterations), (2, 0b1010));
    let mut ids = std::collections::BTreeSet::new();
    for (i, site) in plan.sites.iter().enumerate() {
        let proof = plan.unit_site(site.pc).unwrap();
        let instructions = site.instructions(body).unwrap();
        let Statement::Bind { init, .. } = &instructions[0].op else {
            panic!()
        };
        let Res::Compute { op } = p.resolutions[init.id as usize] else {
            panic!()
        };
        let Inputs::AwaitUnit(operand) = op.bind(init).unwrap() else {
            panic!()
        };
        assert_eq!((init.id, operand.id), (proof.await_id, proof.operand));
        assert!(ids.insert(init.id) && ids.insert(operand.id));
        assert_eq!(site.task_slot, [0, 1, 3][i]);
        assert_eq!(proof.binding, worker.params[site.task_slot].0);
        assert_eq!(instructions.len(), [5, 6, 4][i]);
        assert_eq!(
            (
                site.incoming_mask,
                site.new_spill_mask,
                site.writeback_mask,
                site.outgoing_mask
            ),
            [(0, 7, 0, 7), (7, 0, 4, 6), (6, 0, 0, 6)][i]
        );
        if i == 1 {
            let ExprKind::Match { subject, arms } = &operand.kind else {
                panic!()
            };
            assert_eq!(p.types[subject.id as usize], Type::Bool);
            assert_eq!(arms.len(), 2);
            for (arm, slot) in arms.iter().zip([1, 2]) {
                assert!(ids.insert(arm.result.id));
                assert!(matches!(&arm.result.kind,ExprKind::Ident(s) if *s==worker.params[slot].0));
            }
        } else {
            assert!(matches!(&operand.kind,ExprKind::Ident(s) if *s==proof.binding));
        }
    }
    assert_eq!(plan.spills.len(), 3);
    let index = Type::Int(IntTy::I32);
    for (spill, (name, ty, writable)) in plan.spills.iter().zip([
        ("i", &index, false),
        ("start", &Type::Bool, false),
        ("sum", &index, true),
    ]) {
        assert_eq!(
            (spill.binding.as_str(), &spill.ty, spill.mutable),
            (name, ty, writable)
        );
    }
    let Statement::Assign(write) = &step.instructions(body).unwrap()[3].op else {
        panic!()
    };
    assert_eq!(write.update, Update::Compound(BinOp::Add));
    assert_eq!(write.ty, index);
    assert_eq!(p.types[write.rhs.id as usize], Type::Int(IntTy::I64));
    assert_eq!(
        (0..p.resolutions.len() as ExprId)
            .filter(|&id| p.async_start(id).is_some())
            .count(),
        1
    );
}

#[test]
fn unit_range_parity_follows_roles_not_names_or_literal_offsets() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let s = SOURCE
        .replace("alternate(", "phase(")
        .replace("left", "even_task")
        .replace("right", "odd_task")
        .replace("score(", "calculate(")
        .replace("10 + i", "20 + i")
        .replace("-10 - i", "-20 - i");
    let p = check(&format!("fn extra() {{}}\n{s}")).unwrap();
    let key = format!("m{}::phase", p.entry);
    let plan = p.continuation(&key).unwrap();
    assert!(plan
        .unit_await
        .as_ref()
        .unwrap()
        .matches(&p, &p.functions[&key], plan));
    assert_eq!(plan.sites[1].alternate_task.unwrap().iterations, 0x0a);
}

#[test]
fn unit_range_parity_rejects_other_task_expressions_and_reordered_decisions() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        ("0..4", "0..3"),
        ("0..4", "0..5"),
        ("0..4", "1..4"),
        ("i % 2 == 0", "i % 3 == 0"),
        ("i % 2 == 0", "sum % 2 == 0"),
        ("i % 2 == 0", "!(i < 2) && i <= 3"),
        ("i % 2 == 0", "i % 2 != 1"),
        ("true => left", "true => right"),
        ("false => right", "false => last"),
        ("false => right", "_ => right"),
        (
            "await first;",
            "await match (true) {true=>first,false=>last};",
        ),
        (
            "await last;",
            "await match (start) {true=>first,false=>last};",
        ),
        ("alternate(a, l, r, z)", "alternate(a, l, l, z)"),
        (
            "let pending = alternate(",
            "let other = alternate(a,l,r,z); let pending = alternate(",
        ),
    ] {
        reject_select(SOURCE, old, new);
    }
    // Preserve valid Wang syntax when swapping both arms of the selector.
    let reversed = SOURCE
        .replace("true => left,", "$arm")
        .replace("false => right,", "true => left,")
        .replace("$arm", "false => right,");
    assert!(check(&reversed).is_err());
    assert!(check(&SOURCE.replace("i % 2", "i % 0")).is_err());
}

#[test]
fn unit_range_parity_rejects_an_unbound_score_update_or_progress_effect() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        ("var sum = 0;", "var sum = 1;"),
        ("score(ready, i)", "score(start, i)"),
        ("score(ready, i)", "score(ready, sum)"),
        ("return -10 - i;", "return -11 - i;"),
        ("return 10 + i;", "return 10 - i;"),
        ("sum += value;", "sum -= value;"),
        ("sum += value;", "sum += i;"),
        ("Io.Println(value);", "Io.Println(sum);"),
        ("mark_next(i);", "mark_next(sum);"),
        ("if i == 0", "if i == 1"),
        ("if i == 3", "if i == 2"),
        ("must(done && sum == 2);", "must(start && sum == 2);"),
        ("sum == 2", "sum == 4"),
    ] {
        reject_select(SOURCE, old, new);
    }
}
