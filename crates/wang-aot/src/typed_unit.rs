//! The checked Unit consumer registers its captured Task immediately. No
//! prologue, child allocation, synchronous Join or replay of the receiver.
use super::*;
use wang_core::ir::{ContinuationPlan, ResumeSlot, TaskOutcomeCase};

// Win64 registration only. The IR, ordinary Task selector and generated
// callback never contain these three admission bits. See runtime.c.
const UNIT_FLAG: i64 = 1 << 40;
const EXTRA_SHIFT: u32 = 41;
const SLOT2_ARC: i64 = 1 << 43;

fn capture_marker(slots: &[ResumeSlot]) -> Result<i64, String> {
    use ResumeSlot::{Channel, RetainedArc, Scalar, Task};
    let [Task, Channel | RetainedArc, tail @ ..] = slots else {
        return Err("invalid Unit target or required capture".into());
    };
    let owner = match tail {
        [] | [Scalar] | [Scalar, Scalar] => 0,
        [RetainedArc] | [RetainedArc, Scalar] => SLOT2_ARC,
        _ => return Err("invalid optional Unit captures".into()),
    };
    Ok(UNIT_FLAG | ((tail.len() as i64) << EXTRA_SHIFT) | owner)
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
        // The common proof binds the worker, parameter, immutable local,
        // operation, nominal family and exact await/operand IDs. Separately
        // protect the Win64 lane and let no other packed shape use bit 40.
        if !wang_core::ir::TYPED_ASYNC_ENABLED
            || !unit.matches(self.program, worker, plan)
            || plan.sites.len() != 1
            || !plan.spills.is_empty()
            || plan.sites[0].incoming_mask != 0
            || plan.sites[0].outgoing_mask != 0
            || plan.sites[0].writeback_mask != 0
            || plan.sites[0].new_spill_mask != 0
            || plan.packed_targets() != 1 << 16
            || plan.packed_edges() != 0
        {
            return Err("invalid checked Unit await or reserved native slot".into());
        }
        Ok(plan.packed_targets() | capture_marker(&plan.slots)?)
    }

    pub(super) fn bind_unit_delivery(
        &self,
        b: &mut FunctionBuilder,
        module: usize,
        raw: Value,
        invalid_exit: Block,
    ) -> Value {
        // A private scheduler kind is not the language's nominal case tag.
        // Only the final, certified-unused spill lane is consumed here.
        let kind = b.ins().load(
            types::I64,
            MemFlagsData::trusted(),
            raw,
            Self::RESUME_MASK - 8,
        );
        let ready = b.ins().icmp_imm_s(IntCC::Equal, kind, 1);
        let cancelled = b.ins().icmp_imm_s(IntCC::Equal, kind, 2);
        let failed = b.ins().icmp_imm_s(IntCC::Equal, kind, 3);
        let unsuccessful = b.ins().bor(cancelled, failed);
        let valid = b.ins().bor(ready, unsuccessful);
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
