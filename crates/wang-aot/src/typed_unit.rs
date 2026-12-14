//! Checked Unit consumers register the first captured Task immediately.
//! Later waits rearm the same frame at the authenticated PC, never replaying
//! the receiver or falling back to a synchronous Join.
use super::*;
use wang_core::ir::{ContinuationPlan, ResumeEdge, ResumeSlot, TaskOutcomeCase, RESUME_SPILLS};

// Win64 registration only. The IR, ordinary Task selector and generated
// callback never contain these three admission bits. See runtime.c.
const UNIT_FLAG: i64 = 1 << 40;
const EXTRA_SHIFT: u32 = 41;
const SLOT2_ARC: i64 = 1 << 43;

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
        | [Task, Channel | RetainedArc, Scalar, Scalar]
        | [Task, Task, Channel]
        | [Task, Task, Channel, RetainedArc] => 0,
        [Task, Channel | RetainedArc, RetainedArc]
        | [Task, Channel | RetainedArc | Task, RetainedArc, Scalar] => SLOT2_ARC,
        _ => return Err("invalid Unit captures".into()),
    };
    Ok(UNIT_FLAG | (((slots.len() - 2) as i64) << EXTRA_SHIFT) | owner)
}

impl AotCompiler<'_> {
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
        let (targets, edges) = match plan.sites.as_slice() {
            [only] if only.edge == ResumeEdge::Stop && plan.spills.is_empty() => (1 << 16, 0),
            [first, last]
                if first.edge == ResumeEdge::Jump(last.pc)
                    && last.edge == ResumeEdge::Stop
                    && first.outgoing_mask == last.incoming_mask
                    && (1..=RESUME_SPILLS).contains(&plan.spills.len()) =>
            {
                (0x30004, 2)
            }
            _ => return Err("invalid Unit continuation edges or spill boundary".into()),
        };
        for (index, site) in plan.sites.iter().enumerate() {
            let proof = plan.unit_site(site.pc).ok_or("missing Unit site proof")?;
            if site.pc.number() != index + 1
                || site.task_slot != index
                || site.alternate_task.is_some()
                || proof.await_id != site.await_id
                || worker.params.get(index).map(|(name, _)| name) != Some(&proof.binding)
            {
                return Err("incorrect Unit site, target or operand".into());
            }
        }
        if plan.packed_targets() != targets || plan.packed_edges() != edges {
            return Err("invalid native Unit route".into());
        }
        Ok(targets | capture_marker(&plan.slots)?)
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
