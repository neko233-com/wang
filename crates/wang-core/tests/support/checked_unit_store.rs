//! Front-end only. In particular, never run the three external gates in
//! loop_workers as a side effect of checking its source.
use super::{check, reject_select};
use wang_core::{
    ast::{BinOp, ExprId},
    ir::{
        executable_body, Place, ResumeEdge, ResumeSlot, Statement, StoreValue, Update,
        TYPED_ASYNC_ENABLED,
    },
    types::{IntTy, UIntTy},
    Type,
};

const BYTE: &str = include_str!("typed_unit_accumulator.wang.txt");
const SIGNED: &str = include_str!("typed_unit_loop_workers.wang.txt");

#[test]
fn unit_range_store_binds_a_single_initialized_scalar_and_ordered_updates() {
    let add = Update::Compound(BinOp::Add);
    let byte_writes = [
        (4, add),
        (5, Update::Set),
        (6, Update::Compound(BinOp::Div)),
        (8, add),
    ];
    let signed_writes = [(3, add)];
    for (source, name, ty, ordinal, guard, trips, writes) in [
        (
            BYTE,
            "tally",
            Type::UInt(UIntTy::U8),
            4,
            7,
            4,
            &byte_writes[..],
        ),
        (
            SIGNED,
            "counted",
            Type::Int(IntTy::I32),
            5,
            5,
            3,
            &signed_writes[..],
        ),
    ] {
        let checked = check(source);
        if !TYPED_ASYNC_ENABLED {
            assert!(checked.is_err());
            continue;
        }
        let p = checked.unwrap();
        let key = format!("m{}::{name}", p.entry);
        let worker = &p.functions[&key];
        let plan = p.continuation(&key).unwrap();
        let body = executable_body(&p, worker).unwrap().unwrap();
        assert!(plan.unit_await.as_ref().unwrap().matches(&p, worker, plan));
        let owner = source == BYTE;
        let (live, write, slot, len): (i64, i64, usize, usize) =
            if owner { (15, 8, 3, 10) } else { (7, 4, 2, 7) };
        let exit = live & !1;
        assert_eq!(plan.packed_edges(), 0x602);
        assert_eq!(plan.packed_targets(), (trips << 20) | 0x70024);
        let mut slots = vec![ResumeSlot::Task; 3];
        if owner {
            slots.push(ResumeSlot::RetainedArc);
            assert_eq!(plan.spills[2].ty, worker.params[3].1);
        }
        assert_eq!(plan.slots, slots);
        let [entry, step, last] = &plan.sites[..] else {
            panic!()
        };
        let control = plan.counted_loop.as_ref().unwrap();
        assert_eq!(
            (
                control.initializer,
                control.slot,
                control.trips,
                control.break_at
            ),
            (entry.pc, 0, trips, Some(guard))
        );
        assert_eq!(entry.edge, ResumeEdge::Jump(step.pc));
        assert_eq!(
            step.edge,
            ResumeEdge::Repeat {
                again: step.pc,
                exit: last.pc
            }
        );
        assert_eq!(last.edge, ResumeEdge::Stop);
        let Statement::Range { id, .. } = &body.instructions[ordinal].op else {
            panic!()
        };
        assert_eq!(step.loop_break_target(body, guard), Some(*id));
        assert_eq!(step.loop_break_target(body, guard - 1), None);
        assert_eq!(plan.spills.len(), slot + 1);
        assert_eq!(plan.spills[slot].ty, ty);
        assert_eq!(plan.spills[0].ty, Type::Int(IntTy::I32));
        assert_eq!(plan.spills[1].ty, Type::Bool);
        for (i, s) in plan.spills.iter().enumerate() {
            assert_eq!(s.mutable, i == slot);
            assert_eq!(s.region.depth(), usize::from(i == 0));
        }
        let mut ids = std::collections::BTreeSet::new();
        for (i, s) in plan.sites.iter().enumerate() {
            let u = plan.unit_site(s.pc).unwrap();
            assert!(ids.insert(u.await_id) && ids.insert(u.operand));
            assert_eq!(s.task_slot, i);
            assert!(s.alternate_task.is_none());
            assert_eq!(s.instructions(body).unwrap().len(), [ordinal, len, 4][i]);
            assert_eq!(
                (
                    s.incoming_mask,
                    s.new_spill_mask,
                    s.writeback_mask,
                    s.outgoing_mask
                ),
                [
                    (0, live, 0, live),
                    (live, 0, write, exit),
                    (exit, 0, 0, exit)
                ][i]
            );
        }
        let mut found = Vec::new();
        for (i, inst) in step.instructions(body).unwrap().iter().enumerate() {
            let Statement::Assign(store) = &inst.op else {
                continue;
            };
            assert_eq!(store.ty, ty);
            assert!(
                matches!(store.destination(),Place::Local(name) if name==plan.spills[slot].binding)
            );
            assert!(ids.insert(store.target.id) && ids.insert(store.rhs.id));
            let operands: Vec<_> = store.operands().map(|e| e.id).collect();
            match store.value_plan() {
                StoreValue::Compound {
                    read,
                    operator,
                    rhs,
                } => {
                    assert_eq!(read.id, store.target.id);
                    assert_eq!(store.update, Update::Compound(operator));
                    assert_eq!(operands, [read.id, rhs.id]);
                }
                StoreValue::Set(rhs) => {
                    assert_eq!(store.update, Update::Set);
                    assert_eq!(operands, [rhs.id]);
                }
            }
            found.push((i, store.update));
        }
        assert_eq!(found.as_slice(), writes);
        let calls = 0..p.resolutions.len() as ExprId;
        assert_eq!(
            calls
                .clone()
                .filter(|&id| p.async_start(id).is_some())
                .count(),
            1
        );
        assert_eq!(
            calls
                .filter(|&id| p.is_async_driver_call(id, p.entry, "drive"))
                .count(),
            if owner { 3 } else { 0 }
        );
    }
}

#[test]
fn unit_range_store_is_structural_under_renaming_and_bound_changes() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (src, name, bound) in [(BYTE, "tally", "0..4"), (SIGNED, "counted", "0..3")] {
        let shifted = format!(
            "fn extra() {{}}\n{}",
            src.replace(&format!("{name}("), "compute_step(")
                .replace("sum", "acc")
                .replace("delta(", "increase(")
                .replace("initial(", "seed(")
                .replace("return 250;", "return 255;")
                .replace(" + 2;", " + 3;")
                .replace("i + 1;", "i + 2;")
                .replace("10 + i", "12 + i")
        );
        for n in [1, 8] {
            let p = check(&shifted.replace(bound, &format!("0..{n}"))).unwrap();
            let key = format!("m{}::compute_step", p.entry);
            let plan = p.continuation(&key).unwrap();
            assert_eq!(plan.counted_loop.as_ref().unwrap().trips, n);
            assert!(plan
                .unit_await
                .as_ref()
                .unwrap()
                .matches(&p, &p.functions[&key], plan));
        }
    }
}

#[test]
fn unit_range_store_cannot_change_destination_order_or_failure_path() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        (
            "var sum = initial();",
            "var extra = initial(); var sum = initial();",
        ),
        ("var sum = initial();", "var sum: uint8 = initial();"),
        ("var sum = initial();", "var sum = delta();"),
        ("let local = held.Clone();", "let local = owner.Clone();"),
        ("must(ready);", "must(start);"),
        ("sum += delta();", "sum -= delta();"),
        ("sum += delta();", "sum += initial();"),
        ("sum = advance(sum);", "sum += advance(sum);"),
        ("sum = advance(sum);", "sum = advance(delta());"),
        (
            "sum /= divisor(local.Get(), i);",
            "sum /= divisor(i, local.Get());",
        ),
        (
            "sum /= divisor(local.Get(), i);",
            "sum /= divisor(held.Get(), i);",
        ),
        (
            "sum /= divisor(local.Get(), i);",
            "sum += divisor(local.Get(), i);",
        ),
        ("value < 0 && index == 1", "index == 1 && value < 0"),
        ("value < 0 && index == 1", "value < 0 || index == 1"),
        ("{ return 0; }", "{ return 1; }"),
        ("return value + 2;", "return 2 + value;"),
        ("return index == last;", "return last == index;"),
        ("if stop(i, local.Get())", "if stop(local.Get(), i)"),
        ("break;", "sum += delta(); break;"),
        ("start && done", "done && start"),
        ("drive(1);", "for j in 0..1 {drive(1);}"),
        (
            "let tally_task = tally(",
            "let copy = tally(a,b,c,owner); let tally_task = tally(",
        ),
    ] {
        reject_select(BYTE, old, new);
    }
    // A consistent width change is otherwise valid Wang, but does not
    // authorize a second word format in this private frame.
    let wide = BYTE.replace("uint8", "uint16");
    assert!(check(&wide)
        .unwrap_err()
        .iter()
        .any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN")));
}

#[test]
fn unit_range_store_signed_cannot_alias_the_counter_or_lose_the_guard() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    for (old, new) in [
        ("var sum = 0;", "var sum = 1;"),
        ("var sum = 0;", "var sum = 0; var other=0;"),
        ("must(ready);", "must(ready); var sum = 0;"),
        ("await step;", "await first;"),
        ("sum += i + 1;", "sum += sum + 1;"),
        ("sum += i + 1;", "sum += 1 + i;"),
        ("sum += i + 1;", "sum = i + 1;"),
        ("Io.Println(i);", "Io.Println(sum);"),
        ("if i == 1 {", "if sum == 1 {"),
        ("break;", "continue;"),
        ("Io.Println(10 + i);", "sum += 1;"),
        ("must(done && sum == 3);", "must(sum == 3 && done);"),
        ("must(done && sum == 3);", "must(done || sum == 3);"),
        (
            "let worker = counted(",
            "let copy=counted(a,b,c); let worker = counted(",
        ),
        ("fn main() {", "fn hidden(){Task.Launch(main);} fn main() {"),
    ] {
        reject_select(SIGNED, old, new);
    }
}
