//! Typed set equality over the existing non-owning collection ABI.
use super::*;
use wang_core::ir::set_equality::SetEqualityPlan;

impl AotCompiler<'_> {
    pub(super) fn set_equality(
        &mut self, builder: &mut FunctionBuilder, lhs: Value, rhs: Value, plan: SetEqualityPlan<'_>,
    ) -> Result<Value, String> {
        let distinct = builder.create_block();
        let lengths = builder.create_block();
        let header = builder.create_block();
        let member = builder.create_block();
        let done = builder.create_block();
        builder.append_block_param(header, types::I64);
        builder.append_block_param(done, types::I8);
        let equal = builder.ins().iconst(types::I8, i64::from(plan.result(true)));
        let different = builder.ins().iconst(types::I8, i64::from(plan.result(false)));

        // Caller evaluated both operands once in written order. A distinct
        // checked set must compare its membership, never its pointer value.
        let same = builder.ins().icmp(IntCC::Equal, lhs, rhs);
        builder.ins().brif(same, done, &[BlockArg::Value(equal)], distinct, &[]);

        builder.switch_to_block(distinct);
        let left = builder.ins().icmp_imm_s(IntCC::NotEqual, lhs, 0);
        let right = builder.ins().icmp_imm_s(IntCC::NotEqual, rhs, 0);
        let both = builder.ins().band(left, right);
        builder.ins().brif(both, lengths, &[], done, &[BlockArg::Value(different)]);

        builder.switch_to_block(lengths);
        let len = self.call_runtime(builder, self.runtime.set_len, &[lhs])
            .ok_or("AOT set_len returned no length")?;
        let other_len = self.call_runtime(builder, self.runtime.set_len, &[rhs])
            .ok_or("AOT set_len returned no length")?;
        let same_len = builder.ins().icmp(IntCC::Equal, len, other_len);
        let zero = builder.ins().iconst(types::I64, 0);
        builder.ins().brif(same_len, header, &[BlockArg::Value(zero)], done, &[BlockArg::Value(different)]);

        builder.switch_to_block(header);
        let index = builder.block_params(header)[0];
        let end = builder.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, index, len);
        builder.ins().brif(end, done, &[BlockArg::Value(equal)], member, &[]);

        builder.switch_to_block(member);
        // wang_set_new owns an ordinary contiguous WangSeq, not a ring
        // buffer. This bounded read borrows one already packed key slot.
        // wang_set_has consumes that ABI slot and the same key tag used
        // by Add/Has; no snapshots, ownership transfer, or callback.
        let slot = self.call_runtime(builder, self.runtime.list_get, &[lhs, index])
            .ok_or("AOT set equality could not read a member slot")?;
        let tag = builder.ins().iconst(types::I64, Self::slot_tag(plan.key()));
        let contains = self.call_runtime(builder, self.runtime.set_has, &[rhs, slot, tag])
            .ok_or("AOT set_has returned no membership flag")?;
        let contains = builder.ins().icmp_imm_s(IntCC::NotEqual, contains, 0);
        let next = builder.ins().iadd_imm_s(index, 1);
        builder.ins().brif(contains, header, &[BlockArg::Value(next)], done, &[BlockArg::Value(different)]);

        builder.switch_to_block(done);
        Ok(builder.block_params(done)[0])
    }
}

#[cfg(test)]
mod tests;
