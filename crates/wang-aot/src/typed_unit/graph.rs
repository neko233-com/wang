//! Two consecutive, never nested, selections. An eight-PC single-slot
//! plan uses a different width, different ownership and different edges.
use super::*;
use wang_core::{ir::ResumeRegion, types::IntTy};

pub(super) fn candidate(plan: &ContinuationPlan) -> bool {
    matches!(plan.sites.len(), 7 | 8) && plan.slots.len() == 4
}

pub(super) fn targets(
    p: &CheckedProject,
    worker: &FnDef,
    plan: &ContinuationPlan,
) -> Result<i64, String> {
    use ResumeSlot::{RetainedArc, Task};
    let sites = &plan.sites;
    // checked_unit_targets has already authenticated all source identities
    // and the checked expressions. Recheck the exact native profile too.
    let int = Type::Int(IntTy::I64);
    let (word, edges, branches, epochs) = match (
        plan.slots.as_slice(),
        worker.params.as_slice(),
        sites.len(),
        plan.spills.as_slice(),
    ) {
        (
            [Task, Task, Task, RetainedArc],
            [_, _, _, (_, Type::Arc(t))],
            8,
            [a, held, value, b, another, subtotal, c],
        ) if **t == int
            && a.ty == Type::Bool
            && b.ty == Type::Bool
            && c.ty == Type::Bool
            && held.ty == worker.params[3].1
            && another.ty == held.ty
            && value.ty == int
            && subtotal.ty == int =>
        {
            (
                0x70924_i64,
                0x0080_4040_3008_0806_i64,
                [4, 9],
                [7_i64, 63, 127],
            )
        }
        ([Task, Task, Task, Task], [_, _, _, (_, Type::Task)], 7, [a, b])
            if a.ty == Type::Bool && b.ty == Type::Bool =>
        {
            (0xf3924, 0x0000_4040_3008_0806, [2, 5], [1, 3, 3])
        }
        _ => return Err("invalid consecutive Unit graph captures or spill layout".into()),
    };
    if worker.key != format!("m{}::{}", worker.module, worker.name)
        || !p.functions.get(&worker.key).is_some_and(|f| {
            f.module == worker.module && f.name == worker.name && f.params == worker.params
        })
        || plan.counted_loop.is_some()
        || plan.child_start.is_some()
        || plan.deadline_start.is_some()
        || plan.packed_targets() != word
        || plan.packed_edges() != edges
        || plan
            .spills
            .iter()
            .any(|v| v.mutable || v.region != ResumeRegion::ROOT)
    {
        return Err("incorrect Unit graph identity or native selectors".into());
    }
    let body = executable_body(p, worker)
        .map_err(|e| e.to_string())?
        .ok_or("missing Unit graph body")?;
    let mut incoming = 0;
    for (i, site) in sites.iter().enumerate() {
        let edge = match i {
            0 | 3 => {
                let branch = branches[i / 3];
                let yes = &sites[i + 1];
                let no = &sites[i + 2];
                if yes.region == no.region || site.condition(body, branch).is_none() {
                    return Err("missing ordered Unit decision".into());
                }
                ResumeEdge::Select {
                    branch,
                    on_true: yes.pc,
                    on_false: no.pc,
                }
            }
            1 | 2 => ResumeEdge::Jump(sites[3].pc),
            4 | 5 => ResumeEdge::Jump(sites[6].pc),
            6 if sites.len() == 8 => ResumeEdge::Jump(sites[7].pc),
            _ => ResumeEdge::Stop,
        };
        let slot = ((word >> (i * 2)) & 3) as usize;
        let outgoing = epochs[i / 3];
        let proof = plan
            .unit_site(site.pc)
            .ok_or("missing Unit graph delivery")?;
        if site.pc.number() != i + 1
            || site.task_slot != slot
            || site.edge != edge
            || site.region.depth() != usize::from(matches!(i, 1 | 2 | 4 | 5))
            || (site.region.depth() == 1
                && sites[..i].iter().any(|prior| prior.region == site.region))
            || site.alternate_task.is_some()
            || site.incoming_mask != incoming
            || site.outgoing_mask != outgoing
            || site.new_spill_mask != (outgoing ^ incoming)
            || site.writeback_mask != 0
            || proof.await_id != site.await_id
            || !matches!(worker.params.get(slot), Some((name,Type::Task)) if name==&proof.binding)
        {
            return Err("wrong Unit graph arm, ownership epoch or operand".into());
        }
        incoming = outgoing;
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
fn ordered_decisions_guard_second_branch_and_owner_epochs() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    for (name, source, word, branches, expected_masks) in [
        (
            "chain",
            include_str!("../../../wang-core/tests/support/typed_unit_graph.wang.txt"),
            0x70924_i64,
            [4, 9],
            &[7_i64, 7, 7, 63, 63, 63, 127, 127][..],
        ),
        (
            "graph",
            include_str!("../../../wang-core/tests/support/typed_unit_graph_workers.wang.txt"),
            0xf3924,
            [2, 5],
            &[1, 1, 1, 3, 3, 3, 3][..],
        ),
    ] {
        let build = crate::tests::in_memory_build(source);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let p = compiler.program;
        let key = format!("m{}::{name}", p.entry);
        let worker = &p.functions[&key];
        let plan = p.continuation(&key).unwrap();
        assert!(conditional(p, &key));
        assert!(p.may_unwind_fallible_task(&key));
        assert_eq!(
            compiler
                .module
                .declarations()
                .get_function_decl(compiler.funcs[&key].0)
                .linkage,
            Linkage::Local
        );
        assert!(compiler.task_thunk(&key).is_err());
        let route = compiler.checked_unit_targets(worker, plan).unwrap();
        assert_eq!(route, word | UNIT_FLAG | (2_i64 << EXTRA_SHIFT));
        assert!(typed_scope::child_marker(true, plan, route).is_err());
        assert_eq!(expected_masks.len(), plan.sites.len());
        // Also check the native guard independently of the IR validator.
        let reject = |bad: &ContinuationPlan| {
            assert!(targets(p, worker, bad).is_err());
            assert!(compiler.checked_unit_targets(worker, bad).is_err());
        };
        for (i, &epoch) in expected_masks.iter().enumerate() {
            assert_eq!(plan.sites[i].outgoing_mask, epoch);
            let mut bad = plan.clone();
            bad.sites[i].incoming_mask ^= 1;
            reject(&bad);
        }
        for (i, branch) in [(0, branches[0]), (3, branches[1])] {
            let mut bad = plan.clone();
            bad.sites[i].edge = ResumeEdge::Select {
                branch,
                on_true: plan.sites[i + 2].pc,
                on_false: plan.sites[i + 1].pc,
            };
            assert_eq!(bad.packed_edges(), plan.packed_edges());
            reject(&bad);
            let mut bad = plan.clone();
            bad.sites[i].new_spill_mask ^= 1;
            reject(&bad);
        }
        let mut bad = plan.clone();
        bad.sites[4].await_id = bad.sites[1].await_id;
        reject(&bad);
        let mut bad = plan.clone();
        bad.slots[3] = ResumeSlot::Channel;
        reject(&bad);
        let mut bad = plan.clone();
        bad.sites[4].region = bad.sites[1].region;
        reject(&bad);
        assert!(compiler.resume_thunk(&key).is_ok());
    }
}
