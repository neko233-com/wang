//! One checked signed range. The scheduler owns the
//! repeat budget; the compiled body owns induction and checked stores.
mod parity;
mod writeback;
use super::*;
use wang_core::{ir::ResumeRegion, types::IntTy};

// Private Win64 transport only. Bit 44 belongs to scoped children. A
// finite trip bound does not imply permission to leave before exhaustion.
const GUARDED_BREAK: i64 = 1 << 45;

pub(super) fn targets(
    p: &CheckedProject,
    worker: &FnDef,
    plan: &ContinuationPlan,
) -> Result<i64, String> {
    use ResumeSlot::{RetainedArc, Task};
    let [first, step, last] = plan.sites.as_slice() else {
        return Err("invalid counted Unit site count".into());
    };
    let [counter, start, ..] = plan.spills.as_slice() else {
        return Err("invalid counted Unit spill count".into());
    };
    let range = plan.counted_loop.as_ref().ok_or("missing Unit range")?;
    let parity = step.alternate_task.is_some();
    let (ordinal, iteration_len, writer) = match (parity, range.break_at) {
        (true, None) if range.trips == 4 && parity::matches(worker, plan) => {
            (5, 6, writeback::Writer::I32)
        }
        (false, None) => (5, 4, writeback::Writer::None),
        (false, Some(3)) => (4, 5, writeback::Writer::None),
        (false, Some(5)) => (5, 7, writeback::Writer::I32),
        (false, Some(7)) => (4, 10, writeback::Writer::U8),
        _ => return Err("unproved Unit break site".into()),
    };
    let permit = if range.break_at.is_some() {
        GUARDED_BREAK
    } else {
        0
    };
    // Three Task captures are only legal for the explicit signed writer,
    // not a new general-purpose capture shape.
    let captures = match (
        writer,
        plan.slots.as_slice(),
        worker.params.as_slice(),
        plan.spills.as_slice(),
    ) {
        (writeback::Writer::I32, [Task, Task, Task, Task], [_, _, _, _], [_, _, _]) if parity => {
            capture_marker(&plan.slots)?
        }
        (writeback::Writer::I32, [Task, Task, Task], [_, _, _], [_, _, _]) if !parity => {
            UNIT_FLAG | (1_i64 << EXTRA_SHIFT)
        }
        (
            writeback::Writer::None | writeback::Writer::U8,
            [Task, Task, Task, RetainedArc],
            [_, _, _, (_, Type::Arc(t))],
            [_, _, held, outer],
        ) if **t == Type::Int(IntTy::I64)
            && held.ty == worker.params[3].1
            && (writer != writeback::Writer::None
                || (outer.binding == counter.binding && outer.ty == Type::Int(IntTy::I64))) =>
        {
            capture_marker(&plan.slots)?
        }
        _ => return Err("invalid counted Unit captures or owner".into()),
    };
    let live = (1_i64 << plan.spills.len()) - 1;
    let exit = live & !1;
    let update = writer.mask();
    // UnitAwait::matches has rechecked the checked expressions. Also bind
    // the private permission to the actual lowered range and break target.
    let body = executable_body(p, worker)
        .map_err(|e| e.to_string())?
        .ok_or("missing counted Unit body")?;
    let Some(Statement::Range {
        id,
        binding,
        bounds,
        body: iteration,
    }) = body.instructions.get(ordinal).map(|op| &op.op)
    else {
        return Err("missing checked Unit range".into());
    };
    if worker.key != format!("m{}::{}", worker.module, worker.name)
        || !p.functions.get(&worker.key).is_some_and(|f| {
            f.module == worker.module && f.name == worker.name && f.params == worker.params
        })
        || plan.deadline_start.is_some()
        || plan.child_start.is_some()
        || range.initializer != first.pc
        || range.slot != 0
        || !(1..=8).contains(&range.trips)
        || bounds.integer != Integer::Signed(IntTy::I32)
        || !matches!(bounds.start.kind, ExprKind::Int(0))
        || !matches!(bounds.end.kind, ExprKind::Int(n) if n == range.trips)
        || binding != &counter.binding
        || counter.ty != Type::Int(IntTy::I32)
        || start.ty != Type::Bool
        || iteration.instructions.len() != iteration_len
        || !writer.matches(plan, iteration)
        || range
            .break_at
            .is_some_and(|at| step.loop_break_target(body, at) != Some(*id))
        || plan.spills.iter().enumerate().any(|(i, s)| {
            s.mutable != (update == 1 << i)
                || s.region
                    != if i == 0 {
                        step.region
                    } else {
                        ResumeRegion::ROOT
                    }
        })
    {
        return Err("invalid counted Unit range, break or owner".into());
    }
    let edges = [
        ResumeEdge::Jump(step.pc),
        ResumeEdge::Repeat {
            again: step.pc,
            exit: last.pc,
        },
        ResumeEdge::Stop,
    ];
    for (i, site) in plan.sites.iter().enumerate() {
        let proof = plan
            .unit_site(site.pc)
            .ok_or("missing counted Unit delivery")?;
        let slot = if parity && i == 2 { 3 } else { i };
        if site.pc.number() != i + 1
            || site.task_slot != slot
            || site.alternate_task.is_some() != (parity && i == 1)
            || site.edge != edges[i]
            || site.region.depth() != usize::from(i == 1)
            || site.instructions(body).map(|ops| ops.len()) != Some([ordinal, iteration_len, 4][i])
            || site.incoming_mask != [0, live, exit][i]
            || site.outgoing_mask != [live, exit, exit][i]
            || site.new_spill_mask != [live, 0, 0][i]
            || site.writeback_mask != [0, update, 0][i]
            || proof.await_id != site.await_id
            || !matches!(worker.params.get(slot),Some((name,Type::Task)) if name==&proof.binding)
        {
            return Err("invalid counted Unit site, mask or repeat edge".into());
        }
    }
    let route = if parity {
        parity::ROUTE
    } else {
        0x70024 | (range.trips << 20)
    };
    if plan.packed_targets() != route || plan.packed_edges() != 0x602 {
        return Err("invalid counted Unit selector or edges".into());
    }
    Ok(route | captures | permit | writer.marker())
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn checked_range_guards_have_independent_native_permission() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    for (source, name, old, guarded) in [
        (
            include_str!("../../../wang-core/tests/support/typed_unit_counted_loop.wang.txt"),
            "counted",
            8,
            false,
        ),
        (
            include_str!("../../../wang-core/tests/support/typed_unit_guarded_break.wang.txt"),
            "work",
            4,
            true,
        ),
    ] {
        // Swap bounds as well as testing the actual fixtures: the guard
        // permit cannot be obtained by choosing a particular trip count.
        for n in [old, 1, 12 - old] {
            let source = source.replace(&format!("0..{old}"), &format!("0..{n}"));
            let build = crate::tests::in_memory_build(&source);
            let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
            let p = compiler.program;
            let key = format!("m{}::{name}", p.entry);
            let worker = &p.functions[&key];
            let plan = p.continuation(&key).unwrap();
            assert!(conditional(p, &key));
            assert!(p.may_unwind_fallible_task(&key));
            assert!(compiler.task_thunk(&key).is_err());
            let driver = format!("m{}::drive", p.entry);
            assert!(p.is_async_driver(&driver));
            assert!(compiler.task_thunk(&driver).is_err());
            assert_eq!(
                compiler
                    .module
                    .declarations()
                    .get_function_decl(compiler.funcs[&key].0)
                    .linkage,
                Linkage::Local
            );
            let raw = 0x70024_i64 | (n << 20);
            assert_eq!(plan.packed_targets(), raw);
            assert_eq!(plan.packed_edges(), 0x602);
            let route = compiler.checked_unit_targets(worker, plan).unwrap();
            assert_eq!(
                route,
                raw | UNIT_FLAG | (2_i64 << EXTRA_SHIFT) | if guarded { 1_i64 << 45 } else { 0 }
            );
            assert!(typed_scope::child_marker(true, plan, route).is_err());
            let reject = |bad: &ContinuationPlan| {
                assert!(targets(p, worker, bad).is_err());
                assert!(compiler.checked_unit_targets(worker, bad).is_err());
            };
            let mut bad = plan.clone();
            bad.counted_loop.as_mut().unwrap().break_at = (!guarded).then_some(3);
            assert_eq!(bad.packed_targets(), raw);
            reject(&bad);
            let mut bad = plan.clone();
            bad.counted_loop.as_mut().unwrap().break_at = Some(2);
            reject(&bad);
            let mut bad = plan.clone();
            bad.counted_loop.as_mut().unwrap().slot = 3;
            reject(&bad);
            for invalid in [0, 9, if n == 1 { 8 } else { 1 }] {
                let mut bad = plan.clone();
                bad.counted_loop.as_mut().unwrap().trips = invalid;
                reject(&bad);
            }
            for i in 0..3 {
                let mut bad = plan.clone();
                bad.sites[i].incoming_mask ^= 1;
                reject(&bad);
                let mut bad = plan.clone();
                bad.sites[i].task_slot ^= 1;
                reject(&bad);
            }
            let mut bad = plan.clone();
            bad.sites[1].edge = ResumeEdge::Repeat {
                again: plan.sites[2].pc,
                exit: plan.sites[1].pc,
            };
            assert_eq!(bad.packed_edges(), 0x602);
            reject(&bad);
            let mut bad = plan.clone();
            bad.sites[1].outgoing_mask = 15;
            reject(&bad);
            let mut bad = plan.clone();
            bad.sites[1].writeback_mask = 8;
            reject(&bad);
            let mut bad = plan.clone();
            bad.spills[3].region = plan.sites[1].region;
            reject(&bad);
            let mut bad = plan.clone();
            bad.spills[2].ty = bad.spills[3].ty.clone();
            reject(&bad);
            if n == old {
                assert!(compiler.resume_thunk(&key).is_ok());
            }
        }
    }
}
