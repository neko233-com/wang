//! Checked Unit consumers register the first captured Task immediately.
//! Later waits rearm the same frame at the authenticated PC, never replaying
//! the receiver or falling back to a synchronous Join.
mod counted;
mod graph;
mod lexical;
use super::*;
use wang_core::ir::{ContinuationPlan, ResumeEdge, ResumeSlot, TaskOutcomeCase, RESUME_SPILLS};

// Win64 registration only. The IR, ordinary Task selector and generated
// callback never contain these three admission bits. See runtime.c.
pub(super) const UNIT_FLAG: i64 = 1 << 40;
const EXTRA_SHIFT: u32 = 41;
const SLOT2_ARC: i64 = 1 << 43;
// Code 3: one Task. Eight PCs, a scoped leaf, or an authenticated
// external timer. Never a count in the two-handle width arithmetic.
pub(super) const SINGLE_TASK_MARKER: i64 = UNIT_FLAG | (3 << EXTRA_SHIFT);
const MAXIMUM_EDGES: i64 = 0x0080_4020_1008_0402;
const SELECT_EDGES: i64 = 0x0008_0806;

pub(super) fn conditional(project: &CheckedProject, key: &str) -> bool {
    project.continuation(key).is_some_and(|plan| {
        // A checked Repeat, like a Select, can only enter through its
        // direct start. Never expose its ordinary function or task thunk.
        plan.unit_await.is_some()
            && (plan.sites.len() == 4
                || graph::candidate(plan)
                || plan.counted_loop.is_some()
                || project.async_timer_observer_for(key).is_some()
                || project.async_local_deadline_for(key).is_some())
    })
}

// These are private callback controls, not nominal tags, status Booleans
// (0/1) or the existing release-only control (2). No spill lane is reserved.
const READY: i64 = 3;
const CANCELLED: i64 = 4;
const FAILED: i64 = 5;

pub(super) fn valid_control(b: &mut FunctionBuilder, control: Value) -> Value {
    let offset = b.ins().iadd_imm_s(control, -READY);
    b.ins()
        .icmp_imm_u(IntCC::UnsignedLessThanOrEqual, offset, FAILED - READY)
}

fn capture_marker(slots: &[ResumeSlot]) -> Result<i64, String> {
    use ResumeSlot::{Channel, RetainedArc, Scalar, Task};
    let owner = match slots {
        [Task, Channel | RetainedArc]
        | [Task, Channel | RetainedArc, Scalar]
        | [Task, RetainedArc, Channel]
        | [Task, Channel | RetainedArc, Scalar, Scalar]
        | [Task, Task, Channel]
        | [Task, Task, Channel, RetainedArc]
        | [Task, Task, Task, Channel | RetainedArc | Task] => 0,
        [Task, Channel | RetainedArc, RetainedArc]
        | [Task, Channel | RetainedArc | Task, RetainedArc, Scalar] => SLOT2_ARC,
        _ => return Err("invalid Unit captures".into()),
    };
    Ok(UNIT_FLAG | (((slots.len() - 2) as i64) << EXTRA_SHIFT) | owner)
}

impl AotCompiler<'_> {
    // A Select's adjacency does not encode which arm is true. Match the
    // oriented edges and each initialized epoch before lowering the existing
    // Select. Only root spills can survive either arm's exit.
    fn conditional_unit_targets(
        &self,
        worker: &FnDef,
        plan: &ContinuationPlan,
    ) -> Result<i64, String> {
        use wang_core::{ir::ResumeRegion, types::IntTy};
        use ResumeSlot::{RetainedArc, Task};
        let [first, yes, no, last] = plan.sites.as_slice() else {
            return Err("invalid conditional Unit site count".into());
        };
        let integer = Type::Int(IntTy::I64);
        let (targets, ordinal, mask) = match (
            plan.slots.as_slice(),
            worker.params.as_slice(),
            plan.spills.as_slice(),
        ) {
            (
                [Task, Task, Task, RetainedArc],
                [_, _, _, (_, Type::Arc(inner))],
                [flag, held, outer],
            ) if **inner == integer
                && flag.ty == Type::Bool
                && held.ty == worker.params[3].1
                && outer.ty == integer =>
            {
                (0x70024_i64, 4, 7_i64)
            }
            ([Task, Task, Task, ResumeSlot::Channel], [_, _, _, (_, Type::Channel(t))], [flag])
                if **t == integer
                    && flag.ty == Type::Bool
                    && self
                        .program
                        .async_select_scope_for(&worker.key)
                        .is_some_and(|s| {
                            s.child_key() == worker.key && s.matches(self.program)
                        }) =>
            {
                (0x70024, 3, 1)
            }
            ([Task, Task, Task, Task], [_, _, _, (_, Type::Task)], [flag])
                if flag.ty == Type::Bool =>
            {
                (0xf00e4, 2, 1)
            }
            _ => return Err("invalid conditional Unit owner or spills".into()),
        };
        let body = executable_body(self.program, worker)
            .map_err(|e| e.to_string())?
            .ok_or("missing conditional Unit body")?;
        if worker.key != format!("m{}::{}", worker.module, worker.name)
            || !self.program.functions.get(&worker.key).is_some_and(|f| {
                f.module == worker.module && f.name == worker.name && f.params == worker.params
            })
            || plan
                .spills
                .iter()
                .any(|s| s.mutable || s.region != ResumeRegion::ROOT)
            || yes.region == no.region
            || first.condition(body, ordinal).is_none()
            || plan.packed_targets() != targets
            || plan.packed_edges() != SELECT_EDGES
        {
            return Err("invalid conditional Unit worker or selector".into());
        }
        let edges = [
            ResumeEdge::Select {
                branch: ordinal,
                on_true: yes.pc,
                on_false: no.pc,
            },
            ResumeEdge::Jump(last.pc),
            ResumeEdge::Jump(last.pc),
            ResumeEdge::Stop,
        ];
        for (i, site) in plan.sites.iter().enumerate() {
            let slot = ((targets >> (i * 2)) & 3) as usize;
            let proof = plan
                .unit_site(site.pc)
                .ok_or("missing conditional Unit delivery")?;
            if site.pc.number() != i + 1
                || site.task_slot != slot
                || site.region.depth() != usize::from(i == 1 || i == 2)
                || site.alternate_task.is_some()
                || site.edge != edges[i]
                || site.incoming_mask != if i == 0 { 0 } else { mask }
                || site.new_spill_mask != if i == 0 { mask } else { 0 }
                || site.writeback_mask != 0
                || site.outgoing_mask != mask
                || proof.await_id != site.await_id
                || !matches!(worker.params.get(slot),Some((name, Type::Task)) if name == &proof.binding)
            {
                return Err("invalid conditional Unit edge, operand or ownership epoch".into());
            }
        }
        Ok(targets | capture_marker(&plan.slots)?)
    }

    pub(super) fn checked_unit_targets(
        &self,
        worker: &FnDef,
        plan: &ContinuationPlan,
    ) -> Result<i64, String> {
        let unit = plan
            .unit_await
            .as_ref()
            .ok_or("missing checked Unit await")?;
        // PC1 authenticates the whole plan, including each local operand,
        // match subject and ownership mask. Also guard the exact native
        // selector words: two parameters may hold the *same* Task handle.
        if !wang_core::ir::TYPED_ASYNC_ENABLED || !unit.matches(self.program, worker, plan) {
            return Err("invalid checked Unit await".into());
        }
        if plan.deadline_start.is_some()
            || self.program.async_local_deadline_for(&worker.key).is_some()
        {
            return typed_local_deadline::targets(self.program, worker, plan);
        }
        if let Some(proof) = self.program.async_timer_observer_for(&worker.key) {
            return typed_timer::targets(self.program, worker, plan, proof);
        }
        if plan.counted_loop.is_some() {
            return counted::targets(self.program, worker, plan);
        }
        if plan.sites.len() == 4 {
            return self.conditional_unit_targets(worker, plan);
        }
        if graph::candidate(plan) {
            // Both formats can occupy 7/8 PCs and four capture slots.
            // Only the nested form may select from within the first arm.
            if matches!(plan.sites[1].edge, ResumeEdge::Select { .. }) {
                return lexical::targets(self.program, worker, plan);
            }
            return graph::targets(self.program, worker, plan);
        }
        // The third site may legitimately observe slot zero again. Its
        // selector word then equals a pair's; only the complete graph binds it.
        use ResumeSlot::{Channel, RetainedArc, Scalar, Task};
        let (targets, edges): (i64, i64) = match (plan.sites.len(), plan.slots.as_slice()) {
            (1, [Task, Task, Channel])
                if plan.spills.is_empty()
                    && self.program.async_ancestor_for(&worker.key).is_some() =>
            {
                let proof = self.program.async_ancestor_for(&worker.key).unwrap();
                if worker.key != proof.child_key()
                    || unit.await_id != proof.await_id()
                    || unit.operand != proof.operand()
                    || !proof.matches(self.program)
                {
                    return Err("invalid Unit ancestor capture".into());
                }
                (0x30000, 0)
            }
            (1, [Task, Task] | [Task])
                if plan.spills.is_empty()
                    && self.program.async_failure_for(&worker.key).is_some() =>
            {
                let proof = self.program.async_failure_for(&worker.key).unwrap();
                let branch = worker.key == proof.parent_key();
                if !proof.matches(self.program)
                    || (branch
                        && (unit.await_id != proof.await_id() || unit.operand != proof.operand()))
                    || branch != (plan.slots.len() == 2)
                    || (!branch && worker.key != proof.leaf_key())
                {
                    return Err("invalid failure tree edge".into());
                }
                (if branch { 0x30000 } else { 0x10000 }, 0)
            }
            (1, [Task, Task, Channel] | [Task]) if plan.spills.is_empty() => {
                let proof = self
                    .program
                    .async_drain_for(&worker.key)
                    .ok_or("missing nested Unit edge")?;
                let parent = worker.key == proof.parent_key();
                if !proof.matches(self.program)
                    || (parent
                        && (unit.await_id != proof.await_id() || unit.operand != proof.operand()))
                    || parent != (plan.slots.len() == 3)
                    || (!parent && worker.key != proof.leaf_key())
                {
                    return Err("invalid nested Unit edge".into());
                }
                (if parent { 0x30000 } else { 0x10000 }, 0)
            }
            (1, _) if plan.spills.is_empty() => (0x10000, 0),
            (2, _) if !plan.spills.is_empty() => (0x30004, 2),
            (3, [Task, Task, Task, Channel]) => (0x70024, 0x402),
            (3, [Task, Task, RetainedArc, Scalar])
                if matches!(worker.params.last(), Some((_, Type::Bool))) =>
            {
                (0x30004, 0x402)
            }
            (8, [Task])
                if plan.spills.iter().all(|spill| {
                    matches!(
                        spill.ty,
                        Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_)
                    )
                }) =>
            {
                (0x10000, MAXIMUM_EDGES)
            }
            _ => return Err("invalid Unit continuation shape".into()),
        };
        if plan.spills.len() > RESUME_SPILLS {
            return Err("Unit continuation exceeds native spill slots".into());
        }
        let mut incoming = 0;
        for (index, site) in plan.sites.iter().enumerate() {
            let proof = plan.unit_site(site.pc).ok_or("missing Unit site proof")?;
            let slot = ((targets >> (2 * index)) & 3) as usize;
            let edge = plan
                .sites
                .get(index + 1)
                .map_or(ResumeEdge::Stop, |next| ResumeEdge::Jump(next.pc));
            if site.pc.number() != index + 1
                || site.task_slot != slot
                || site.alternate_task.is_some()
                || site.edge != edge
                || site.incoming_mask != incoming
                || site.writeback_mask != 0
                || proof.await_id != site.await_id
                || worker.params.get(slot).map(|(name, _)| name) != Some(&proof.binding)
            {
                return Err("incorrect Unit site, target, spill boundary or operand".into());
            }
            incoming = site.outgoing_mask;
        }
        if plan.packed_targets() != targets || plan.packed_edges() != edges {
            return Err("invalid native Unit route".into());
        }
        let marker = match plan.slots.as_slice() {
            [Task] => SINGLE_TASK_MARKER,
            [Task, Task] if plan.sites.len() == 1 => UNIT_FLAG,
            slots => capture_marker(slots)?,
        };
        Ok(targets | marker)
    }

    pub(super) fn bind_unit_delivery(
        &self,
        b: &mut FunctionBuilder,
        module: usize,
        control: Value,
        raw: Value,
        invalid_exit: Block,
    ) -> Value {
        let ready = b.ins().icmp_imm_s(IntCC::Equal, control, READY);
        let cancelled = b.ins().icmp_imm_s(IntCC::Equal, control, CANCELLED);
        let valid = valid_control(b, control);
        let project = b.create_block();
        let reject = b.create_block();
        b.ins().brif(valid, project, &[], reject, &[]);
        b.switch_to_block(reject);
        let rejected = b.ins().iconst(types::I64, -1);
        b.ins()
            .store(MemFlagsData::trusted(), rejected, raw, Self::RESUME_ACTION);
        b.ins().jump(invalid_exit, &[]);
        b.switch_to_block(project);
        let tag = |case: TaskOutcomeCase| case.unit_descriptor(module).tag_word() as i64;
        let ready_tag = b.ins().iconst(types::I64, tag(TaskOutcomeCase::Ready));
        let cancelled_tag = b.ins().iconst(types::I64, tag(TaskOutcomeCase::Cancelled));
        let failed_tag = b.ins().iconst(types::I64, tag(TaskOutcomeCase::Failed));
        let status = b.ins().select(cancelled, cancelled_tag, failed_tag);
        b.ins().select(ready, ready_tag, status)
    }
}

#[cfg(test)]
mod tests {
    use super::{capture_marker, ResumeSlot::*};

    #[test]
    fn paired_unit_capture_marker_accepts_only_the_three_checked_shapes() {
        for (slots, bits) in [
            (&[Task, Task, Channel][..], 1_i64),
            (&[Task, Task, Channel, RetainedArc][..], 2),
            (&[Task, Task, RetainedArc, Scalar][..], 6),
        ] {
            assert_eq!(capture_marker(slots).unwrap(), (1_i64 << 40) | (bits << 41));
        }
        for invalid in [
            &[Task, Task][..],
            &[Task, Task, Scalar],
            &[Task, Task, RetainedArc],
            &[Task, Task, RetainedArc, RetainedArc],
            &[Task, Task, Channel, Scalar],
            &[Task, Task, Task, Scalar],
        ] {
            assert!(capture_marker(invalid).is_err());
        }
    }

    #[test]
    fn private_unit_capture_marker_encodes_only_the_proved_width_and_owner() {
        for second in [Channel, RetainedArc] {
            for (tail, bits) in [
                (&[][..], 0_i64),
                (&[Scalar][..], 1),
                (&[Scalar, Scalar][..], 2),
                (&[RetainedArc][..], 5),
                (&[RetainedArc, Scalar][..], 6),
            ] {
                let mut slots = vec![Task, second];
                slots.extend_from_slice(tail);
                assert_eq!(
                    capture_marker(&slots).unwrap(),
                    (1_i64 << 40) | (bits << 41)
                );
            }
        }
        for invalid in [
            &[Task][..],
            &[Scalar, Channel],
            &[Task, Scalar],
            &[Task, Task],
            &[Task, Channel, Channel],
            &[Task, RetainedArc, Task],
            &[Task, Channel, Scalar, RetainedArc],
            &[Task, Channel, Scalar, Scalar, Scalar],
        ] {
            assert!(capture_marker(invalid).is_err());
        }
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
fn paired_unit_rechecks_second_site_and_spill_contract() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_two_joins.wang.txt"
    ));
    let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    for (name, bits) in [("work", 2_i64), ("partial", 6), ("drain_two", 1)] {
        let worker = &compiler.program.functions[&format!("m{}::{name}", compiler.program.entry)];
        let plan = compiler.program.continuation(&worker.key).unwrap();
        assert_eq!(
            compiler.checked_unit_targets(worker, plan).unwrap(),
            0x30004 | UNIT_FLAG | (bits << EXTRA_SHIFT)
        );

        let mut wrong = plan.clone();
        wrong.sites[1].task_slot = 0;
        assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
        let mut wrong = plan.clone();
        wrong.sites[1].await_id = wrong.sites[0].await_id;
        assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
        let mut wrong = plan.clone();
        wrong.sites[0].edge = ResumeEdge::Stop;
        assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
        let mut wrong = plan.clone();
        wrong.sites[1].incoming_mask ^= 1;
        assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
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
fn unit_chain_rechecks_third_selector_and_spill_epoch() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_chain.wang.txt"
    ));
    let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    for (name, word, slot, mask) in [
        ("chain", 0x70024_i64, 2_usize, 15_i64),
        ("spill_failure", 0x30004 | SLOT2_ARC, 0, 31),
    ] {
        let worker = &compiler.program.functions[&format!("m{}::{name}", compiler.program.entry)];
        let plan = compiler.program.continuation(&worker.key).unwrap();
        assert_eq!(
            compiler.checked_unit_targets(worker, plan).unwrap(),
            UNIT_FLAG | word | (2_i64 << EXTRA_SHIFT)
        );
        assert_eq!(plan.packed_edges(), 0x402);
        assert_eq!(plan.sites[2].task_slot, slot);
        assert_eq!(plan.sites[2].incoming_mask, mask);

        let mut wrong = plan.clone();
        wrong.sites[2].task_slot = 2 - slot;
        assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
        let mut wrong = plan.clone();
        wrong.sites[2].await_id = wrong.sites[0].await_id;
        assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
        let mut wrong = plan.clone();
        wrong.sites[2].incoming_mask ^= 1;
        assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
        let mut wrong = plan.clone();
        wrong.sites[1].edge = ResumeEdge::Stop;
        assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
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
fn unit_chain_driver_is_local_and_only_accepts_checked_call_ids() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_chain.wang.txt"
    ));
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let module = compiler.program.entry;
    let key = format!("m{module}::drive");
    assert!(compiler.program.is_async_driver(&key));
    let driver = compiler.funcs[&key].0;
    assert_eq!(
        compiler
            .module
            .declarations()
            .get_function_decl(driver)
            .linkage,
        Linkage::Local
    );
    let main = &compiler.program.functions[&format!("m{module}::main")];
    let body = executable_body(compiler.program, main).unwrap().unwrap();
    let call = body
        .instructions
        .iter()
        .find_map(|ins| match &ins.op {
            Statement::Evaluate(expr)
                if compiler
                    .program
                    .is_async_driver_call(expr.id, module, "drive") =>
            {
                Some(expr)
            }
            _ => None,
        })
        .expect("direct drive(4) from main");
    let plan = compiler.call_plan(call).unwrap();
    assert_eq!(compiler.checked_direct_key(call, plan).unwrap(), key);
    assert!(
        compiler.fn_key_of(call).is_none(),
        "driver is not a named callback"
    );
    let ExprKind::Call { callee, .. } = &call.kind else {
        panic!("expected a call");
    };
    assert!(compiler.checked_direct_key(callee, plan).is_err());
    assert!(compiler.task_thunk(&key).is_err());
    assert!(!compiler.thunk_ids.contains_key(&key));
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn unit_maximum_keeps_all_twelve_spills_and_authenticates_every_pc() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_sequence_limit.wang.txt"
    ));
    let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let worker = &compiler.program.functions[&format!("m{}::maximum", compiler.program.entry)];
    let plan = compiler.program.continuation(&worker.key).unwrap();
    assert_eq!(plan.slots, [ResumeSlot::Task]);
    assert_eq!(plan.sites.len(), 8);
    assert_eq!(plan.spills.len(), 12);
    assert_eq!(plan.packed_targets(), 0x10000);
    assert_eq!(plan.packed_edges(), MAXIMUM_EDGES);
    assert_eq!(
        compiler.checked_unit_targets(worker, plan).unwrap(),
        0x10000 | UNIT_FLAG | (3_i64 << EXTRA_SHIFT)
    );

    let mut saved = 0;
    for (i, mask) in [7, 31, 127, 511, 1023, 2047, 4095, 4095]
        .into_iter()
        .enumerate()
    {
        let site = &plan.sites[i];
        assert_eq!(site.task_slot, 0);
        assert_eq!(site.incoming_mask, saved);
        assert_eq!(site.new_spill_mask, mask ^ saved);
        assert_eq!(site.outgoing_mask, mask);
        saved = mask;
        let mut wrong = plan.clone();
        wrong.sites[i].task_slot = 1;
        assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
        let mut wrong = plan.clone();
        wrong.sites[i].incoming_mask ^= 1 << 11;
        assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
    }
    let mut wrong = plan.clone();
    wrong.sites[7].await_id = wrong.sites[0].await_id;
    assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
    let mut wrong = plan.clone();
    wrong.sites[6].edge = ResumeEdge::Stop;
    assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
    let mut wrong = plan.clone();
    wrong.slots.push(ResumeSlot::Channel);
    assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn unit_select_rejects_wrong_orientation_masks_and_worker() {
    use ResumeSlot::{Channel, RetainedArc, Task};
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    for (name, source, route, slot, mask, branch) in [
        (
            "run",
            include_str!("../../wang-core/tests/support/typed_unit_branch.wang.txt"),
            0x70024_i64,
            RetainedArc,
            7_i64,
            4_usize,
        ),
        (
            "branch",
            include_str!("../../wang-core/tests/support/typed_unit_branch_workers.wang.txt"),
            0xf00e4,
            Task,
            1,
            2,
        ),
    ] {
        let build = crate::tests::in_memory_build(source);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let p = compiler.program;
        let key = format!("m{}::{name}", p.entry);
        let worker = &p.functions[&key];
        let plan = p.continuation(&key).unwrap();
        let expected = route | UNIT_FLAG | (2_i64 << EXTRA_SHIFT);
        assert_eq!(
            compiler.checked_unit_targets(worker, plan).unwrap(),
            expected
        );
        assert_eq!(plan.slots, [Task, Task, Task, slot]);
        assert_eq!(plan.packed_edges(), SELECT_EDGES);
        assert_eq!(plan.sites[0].new_spill_mask, mask);
        assert_eq!(
            plan.sites[0].edge,
            ResumeEdge::Select {
                branch,
                on_true: plan.sites[1].pc,
                on_false: plan.sites[2].pc,
            }
        );
        let id = compiler.funcs[&key].0;
        assert_eq!(
            compiler.module.declarations().get_function_decl(id).linkage,
            Linkage::Local
        );
        let cached = compiler.resume_thunk(&key).unwrap();
        assert_eq!(compiler.resume_thunk(&key).unwrap(), cached);
        assert!(compiler.task_thunk(&key).is_err());
        let helper = &p.functions[&format!("m{}::choose", p.entry)];
        assert!(compiler.checked_unit_targets(helper, plan).is_err());
        let mut wrong = worker.clone();
        wrong.name = helper.name.clone();
        assert!(compiler.checked_unit_targets(&wrong, plan).is_err());

        // Check native refusal independently of the shared proof. Swapping
        // arm polarity changes no bit in the packed adjacency matrix.
        let rejected = |wrong: &ContinuationPlan| {
            assert!(compiler.conditional_unit_targets(worker, wrong).is_err());
            assert!(compiler.checked_unit_targets(worker, wrong).is_err());
        };
        let mut wrong = plan.clone();
        wrong.sites[0].edge = ResumeEdge::Select {
            branch,
            on_true: plan.sites[2].pc,
            on_false: plan.sites[1].pc,
        };
        assert_eq!(wrong.packed_edges(), plan.packed_edges());
        rejected(&wrong);
        let mut wrong = plan.clone();
        wrong.sites[0].edge = ResumeEdge::Select {
            branch: branch + 1,
            on_true: plan.sites[1].pc,
            on_false: plan.sites[2].pc,
        };
        rejected(&wrong);
        let mut wrong = plan.clone();
        wrong.sites[2].region = plan.sites[1].region;
        rejected(&wrong);
        let mut wrong = plan.clone();
        wrong.sites[1].edge = ResumeEdge::Jump(plan.sites[2].pc);
        rejected(&wrong);
        for other in [Channel, if slot == Task { RetainedArc } else { Task }] {
            let mut wrong = plan.clone();
            wrong.slots[3] = other;
            rejected(&wrong);
        }
        for i in 0..4 {
            let mut wrong = plan.clone();
            wrong.sites[i].task_slot ^= 1;
            rejected(&wrong);
            let mut wrong = plan.clone();
            wrong.sites[i].incoming_mask ^= 1;
            rejected(&wrong);
            let mut wrong = plan.clone();
            wrong.sites[i].new_spill_mask ^= 2;
            rejected(&wrong);
            let mut wrong = plan.clone();
            wrong.sites[i].outgoing_mask ^= 1;
            rejected(&wrong);
        }
        let mut wrong = plan.clone();
        wrong.sites.pop();
        rejected(&wrong);
        if slot == RetainedArc {
            let driver = format!("m{}::drive", p.entry);
            assert!(p.is_async_driver(&driver));
            assert!(compiler.task_thunk(&driver).is_err());
        }
    }
}
