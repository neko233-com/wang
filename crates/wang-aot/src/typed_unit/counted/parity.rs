//! Four-Task selected wait. UnitAwait::matches authenticates the
//! induction predicate and both lexical arms. The scheduler consumes
//! only this immutable schedule, never a second evaluation of the match.
use super::*;

// Three selectors 0,1,3; four Tasks; four trips; at PC2 switch to
// slot two on odd iterations. Packed schedule zero means parity.
pub(super) const ROUTE: i64 = 0x224f0034;

pub(super) fn selection(
    p: &CheckedProject,
    worker: &FnDef,
    plan: &ContinuationPlan,
) -> Result<Option<i64>, String> {
    let proof = p.async_scheduled_for(&worker.key);
    let Some(alt) = plan.sites[1].alternate_task else {
        if proof.is_some() {
            return Err("missing scheduled operand".into());
        }
        return Ok(None);
    };
    // The machine encoding also maps an empty schedule to zero. Require
    // the actual IR bitset before consuming its canonical packed form.
    let [_, (primary, Type::Task), (other, Type::Task), _] = worker.params.as_slice() else {
        return Err("invalid alternate captures".into());
    };
    if primary == other || alt.slot != 2 {
        return Err("invalid alternate slot".into());
    }
    match (alt.iterations, proof) {
        (0x0a, None) => Ok(Some(ROUTE)),
        (3, Some(s)) if worker.key == s.child_key() && s.matches(p) => {
            Ok(Some(typed_scheduled::ROUTE))
        }
        _ => Err("invalid checked Unit schedule".into()),
    }
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn signed_parity_is_a_closed_alternate_epoch() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../../../wang-core/tests/support/typed_unit_alternating_workers.wang.txt"
    ));
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let p = compiler.program;
    let key = format!("m{}::alternate", p.entry);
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
    assert_eq!(plan.packed_targets(), ROUTE);
    assert_eq!(plan.packed_edges(), 0x602);
    let route = compiler.checked_unit_targets(worker, plan).unwrap();
    assert_eq!(route, ROUTE | UNIT_FLAG | (2_i64 << 41) | (1_i64 << 46));
    assert!(typed_scope::child_marker(true, plan, route).is_err());

    let reject = |bad: &ContinuationPlan| {
        assert!(targets(p, worker, bad).is_err());
        assert!(compiler.checked_unit_targets(worker, bad).is_err());
    };
    for bits in [0, 3, 5, 0x1a, 0xaa] {
        let mut bad = plan.clone();
        bad.sites[1].alternate_task.as_mut().unwrap().iterations = bits;
        if bits == 0 {
            assert_eq!(bad.packed_targets(), ROUTE);
        }
        reject(&bad);
    }
    for i in [0, 1, 3] {
        let mut bad = plan.clone();
        bad.sites[1].alternate_task.as_mut().unwrap().slot = i;
        reject(&bad);
    }
    let mut bad = plan.clone();
    bad.sites[1].alternate_task = None;
    reject(&bad);
    let mut bad = plan.clone();
    bad.sites[2].alternate_task = plan.sites[1].alternate_task;
    assert_eq!(bad.packed_targets(), ROUTE);
    reject(&bad);
    let mut bad = plan.clone();
    bad.counted_loop.as_mut().unwrap().break_at = Some(5);
    reject(&bad);
    let mut bad = plan.clone();
    bad.counted_loop.as_mut().unwrap().trips = 3;
    reject(&bad);
    let mut bad = plan.clone();
    bad.slots[3] = ResumeSlot::RetainedArc;
    reject(&bad);
    let mut bad = plan.clone();
    bad.spills[2].ty = Type::Int(IntTy::I64);
    reject(&bad);
    let mut bad = plan.clone();
    bad.spills[1].mutable = true;
    reject(&bad);
    let mut bad = plan.clone();
    bad.sites[1].edge = ResumeEdge::Repeat {
        again: plan.sites[2].pc,
        exit: plan.sites[1].pc,
    };
    assert_eq!(bad.packed_edges(), 0x602);
    reject(&bad);
    for i in 0..3 {
        let mut bad = plan.clone();
        bad.sites[i].task_slot = 2;
        reject(&bad);
        let mut bad = plan.clone();
        bad.sites[i].writeback_mask ^= 4;
        reject(&bad);
        let mut bad = plan.clone();
        bad.sites[i].outgoing_mask ^= 1;
        reject(&bad);
    }
    assert!(compiler.resume_thunk(&key).is_ok());
}
