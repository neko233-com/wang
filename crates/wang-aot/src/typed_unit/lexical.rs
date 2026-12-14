//! The root and true outer arm each select once. Only scalars can cross
//! the inner wait in the outer arm; an arm-local Arc never enters the frame.
use super::*;
use wang_core::{
    ir::ResumeRegion,
    types::{FloatTy, IntTy},
};

pub(super) fn targets(
    p: &CheckedProject,
    worker: &FnDef,
    plan: &ContinuationPlan,
) -> Result<i64, String> {
    use ResumeSlot::{RetainedArc, Task};
    let sites = &plan.sites;
    // UnitAwait::matches authenticated the typed statements and conditions
    // against both checked bodies. Verify the private representation too.
    let int = Type::Int(IntTy::I64);
    let (word, edges, branch, inner_group, epochs) = match (
        plan.slots.as_slice(),
        worker.params.as_slice(),
        sites.len(),
        plan.spills.as_slice(),
    ) {
        (
            [Task, Task, Task, RetainedArc],
            [_, _, _, (_, Type::Arc(t))],
            8,
            [a, held, value, b, shadow, scale, joined],
        ) if **t == int
            && a.ty == Type::Bool
            && held.ty == worker.params[3].1
            && value.ty == int
            && b.ty == Type::Bool
            && shadow.ty == int
            && scale.ty == Type::Float(FloatTy::F64)
            && joined.ty == Type::Bool =>
        {
            (
                0x70a24_i64,
                0x0080_4040_1010_0c22_i64,
                [4, 4],
                3..6,
                [0_i64, 7, 63, 63, 63, 7, 7, 71],
            )
        }
        ([Task, Task, Task, Task], [_, _, _, (_, Type::Task)], 7, [a, b, local])
            if a.ty == Type::Bool && b.ty == Type::Bool && local.ty == Type::Int(IntTy::I32) =>
        {
            (
                0xf0b24,
                0x0000_4040_1010_0c22,
                [2, 3],
                1..3,
                [0, 1, 7, 7, 7, 1, 1, 0],
            )
        }
        _ => return Err("invalid nested Unit captures or spill types".into()),
    };
    let outer = sites[1].region;
    if worker.key != format!("m{}::{}", worker.module, worker.name)
        || !p.functions.get(&worker.key).is_some_and(|f| {
            f.module == worker.module && f.name == worker.name && f.params == worker.params
        })
        || sites
            .iter()
            .enumerate()
            .any(|(i, site)| site.pc.number() != i + 1)
        || plan.counted_loop.is_some()
        || plan.child_start.is_some()
        || plan.deadline_start.is_some()
        || plan.packed_targets() != word
        || plan.packed_edges() != edges
        || outer != sites[4].region
        || outer == sites[5].region
        || sites[2].region == sites[3].region
        || plan.spills.iter().enumerate().any(|(i, v)| {
            v.mutable
                || v.region
                    != if inner_group.contains(&i) {
                        outer
                    } else {
                        ResumeRegion::ROOT
                    }
        })
    {
        return Err("stale nested Unit region, selector or owner".into());
    }
    let body = executable_body(p, worker)
        .map_err(|e| e.to_string())?
        .ok_or("missing nested Unit body")?;
    for (i, site) in sites.iter().enumerate() {
        let edge = match i {
            0 | 1 => {
                let ordinal = branch[i];
                if site.condition(body, ordinal).is_none() {
                    return Err("missing nested condition".into());
                }
                ResumeEdge::Select {
                    branch: ordinal,
                    on_true: sites[i + 1].pc,
                    on_false: sites[if i == 0 { 5 } else { 3 }].pc,
                }
            }
            2 | 3 => ResumeEdge::Jump(sites[4].pc),
            4 | 5 => ResumeEdge::Jump(sites[6].pc),
            6 if sites.len() == 8 => ResumeEdge::Jump(sites[7].pc),
            _ => ResumeEdge::Stop,
        };
        let slot = ((word >> (2 * i)) & 3) as usize;
        let incoming = epochs[i];
        // Both successors of a decision have the same incoming mask. At
        // the lexical exit outgoing is a strict subset, not a new write.
        let outgoing = match edge {
            ResumeEdge::Select { on_true, .. } => epochs[on_true.number() - 1],
            ResumeEdge::Jump(next) => epochs[next.number() - 1],
            _ => incoming,
        };
        let proof = plan
            .unit_site(site.pc)
            .ok_or("missing nested Unit delivery")?;
        if site.task_slot != slot
            || site.edge != edge
            || site.region.depth() != [0, 1, 2, 2, 1, 1, 0, 0][i]
            || site.alternate_task.is_some()
            || site.incoming_mask != incoming
            || site.outgoing_mask != outgoing
            || site.new_spill_mask != (outgoing & !incoming)
            || site.writeback_mask != 0
            || proof.await_id != site.await_id
            || !matches!(worker.params.get(slot),Some((name,Type::Task)) if name==&proof.binding)
        {
            return Err("invalid nested Unit edge, operand or spill lifetime".into());
        }
    }
    Ok(word | capture_marker(&plan.slots)?)
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn checked_nested_decisions_restore_only_root_epochs() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    for (source, word, ordinals, incoming) in [
        (
            include_str!("../../../wang-core/tests/support/typed_unit_nested_graph.wang.txt"),
            0x70a24_i64,
            [4, 4],
            &[0_i64, 7, 63, 63, 63, 7, 7, 71][..],
        ),
        (
            include_str!("../../../wang-core/tests/support/typed_unit_nested_workers.wang.txt"),
            0xf0b24,
            [2, 3],
            &[0, 1, 7, 7, 7, 1, 1][..],
        ),
    ] {
        let build = crate::tests::in_memory_build(source);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let p = compiler.program;
        let key = format!("m{}::nested", p.entry);
        let worker = &p.functions[&key];
        let plan = p.continuation(&key).unwrap();
        assert!(conditional(p, &key));
        assert!(p.may_unwind_fallible_task(&key));
        assert!(compiler.task_thunk(&key).is_err());
        assert_eq!(
            compiler
                .module
                .declarations()
                .get_function_decl(compiler.funcs[&key].0)
                .linkage,
            Linkage::Local
        );
        let route = compiler.checked_unit_targets(worker, plan).unwrap();
        assert_eq!(route, word | UNIT_FLAG | (2_i64 << EXTRA_SHIFT));
        assert!(typed_scope::child_marker(true, plan, route).is_err());
        assert!(graph::targets(p, worker, plan).is_err());
        assert_eq!(incoming.len(), plan.sites.len());
        let reject = |bad: &ContinuationPlan| {
            assert!(targets(p, worker, bad).is_err());
            assert!(compiler.checked_unit_targets(worker, bad).is_err());
        };
        assert_eq!(plan.sites[4].new_spill_mask, 0);
        assert_eq!(plan.sites[4].outgoing_mask, plan.sites[5].outgoing_mask);
        for (i, &epoch) in incoming.iter().enumerate() {
            assert_eq!(plan.sites[i].incoming_mask, epoch);
            let mut bad = plan.clone();
            bad.sites[i].incoming_mask ^= 2;
            reject(&bad);
        }
        for (i, branch) in [(0, ordinals[0]), (1, ordinals[1])] {
            let mut bad = plan.clone();
            bad.sites[i].edge = ResumeEdge::Select {
                branch,
                on_true: plan.sites[if i == 0 { 5 } else { 3 }].pc,
                on_false: plan.sites[i + 1].pc,
            };
            assert_eq!(bad.packed_edges(), plan.packed_edges());
            reject(&bad);
        }
        let mut bad = plan.clone();
        bad.sites[4].outgoing_mask = plan.sites[4].incoming_mask;
        reject(&bad);
        let mut bad = plan.clone();
        bad.sites[4].new_spill_mask = plan.sites[4].incoming_mask ^ plan.sites[4].outgoing_mask;
        reject(&bad);
        let mut bad = plan.clone();
        bad.sites[4].region = plan.sites[5].region;
        reject(&bad);
        let mut bad = plan.clone();
        bad.sites[2].edge = ResumeEdge::Jump(plan.sites[6].pc);
        reject(&bad);
        let inner = if plan.sites.len() == 8 { 4 } else { 2 };
        let mut bad = plan.clone();
        bad.spills[inner].region = plan.sites[5].region;
        reject(&bad);
        if plan.sites.len() == 8 {
            assert_eq!(plan.spills[2].binding, plan.spills[4].binding);
            assert_ne!(plan.spills[2].region, plan.spills[4].region);
            assert_eq!(plan.sites[6].new_spill_mask, 64);
            let mut bad = plan.clone();
            bad.spills[4].ty = plan.spills[1].ty.clone();
            reject(&bad);
            let driver = format!("m{}::drive", p.entry);
            assert!(p.is_async_driver(&driver));
            assert!(compiler.task_thunk(&driver).is_err());
        }
        assert!(compiler.resume_thunk(&key).is_ok());
    }
}
