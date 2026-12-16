use super::*;
use cranelift_codegen::ir::TrapCode;
use wang_core::ir::QueueReadOp;

impl AotCompiler<'_> {
    pub(super) fn checked_queue_read(
        &mut self, builder: &mut FunctionBuilder, state: &FnState, receiver: Value,
        op: QueueReadOp, element: &Type,
    ) -> Result<Value, String> {
        let len = self.call_runtime(builder, self.runtime.queue_len, &[receiver])
            .ok_or("AOT Queue.Len returned no value")?;
        let empty = builder.ins().icmp_imm_s(IntCC::Equal, len, 0);
        let fail = builder.create_block();
        let ready = builder.create_block();
        builder.ins().brif(empty, fail, &[], ready, &[]);
        builder.switch_to_block(fail);
        let message = op.empty_message();
        self.emit_checked_task_failure(builder, state, message)?;
        self.emit_fail(builder, message)?;
        self.emit_test_failure_check(builder, state)?;
        // The C reader uses zero as its fallback, but zero is also a valid
        // payload. No failed edge may synthesize or decode a slot.
        builder.ins().trap(TrapCode::unwrap_user(1));

        builder.switch_to_block(ready);
        let read = match op {
            QueueReadOp::Peek => self.runtime.queue_peek,
            QueueReadOp::Pop => self.runtime.queue_pop,
        };
        let slot = self.call_runtime(builder, read, &[receiver])
            .ok_or("AOT checked Queue reader returned no value")?;
        Ok(self.value_from_slot(builder, slot, element))
    }
}
