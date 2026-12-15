//! Private exact-size stack rows for checked packed record locals.
use super::*;
use cranelift_codegen::ir::{StackSlot, StackSlotData, StackSlotKind, TrapCode};
use wang_core::ir::{PackedRecordInit, PackedRecordLayout, PackedRecordRead, PACKED_INDEX_ERROR};

#[derive(Clone, Copy)]
pub(super) struct PackedLocalSlot {
    declaration: u32,
    slot: StackSlot,
    layout: PackedRecordLayout,
}

impl AotCompiler<'_> {
    pub(super) fn init_packed_local(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        id: u32,
        plan: PackedRecordInit<'_>,
    ) -> Result<(), String> {
        if state.fallible_task_frame
            || state.packed_local.iter().flatten().any(|place| place.declaration == id)
        {
            return Err("invalid checked packed local frame".into());
        }
        let entry = state.packed_local.iter().position(Option::is_none)
            .ok_or("too many checked packed local stack slots")?;
        let layout = plan.layout;
        let word_ptr = self.module.target_config().pointer_type();
        let slot = builder.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            layout.bytes() as u32,
            layout.align().trailing_zeros() as u8,
        ));
        if layout.align() == 8 {
            let base = builder.ins().stack_addr(word_ptr, slot, 0);
            let misaligned = builder.ins().band_imm(base, 7);
            // Independent machine check: a target that fails its requested
            // stack alignment must not run the program with misaligned rows.
            builder.ins().trapnz(misaligned, TrapCode::user(1).expect("valid trap code"));
        }
        for (row, item) in plan.items.iter().enumerate() {
            let value = self.expr(builder, state, item)?;
            if builder.func.dfg.value_type(value) != types::I32X4 {
                return Err("invalid checked packed local record carrier".into());
            }
            for lane in 0..layout.row_words() {
                let word = builder.ins().extractlane(value, lane as u8);
                let offset = row * layout.stride() + lane * std::mem::size_of::<u32>();
                builder
                    .ins()
                    .stack_store(word_ptr, word, slot, offset as i32);
            }
        }
        state.packed_local[entry] = Some(PackedLocalSlot { declaration: id, slot, layout });
        Ok(())
    }

    fn packed_row_address(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        declaration: u32,
        layout: PackedRecordLayout,
        index: &Expr,
    ) -> Result<Value, String> {
        let place = state.packed_local.iter().flatten()
            .find(|place| place.declaration == declaration)
            .ok_or("missing checked packed local stack slot")?;
        if layout != place.layout || state.fallible_task_frame {
            return Err("invalid checked packed local stack access".into());
        }
        let slot = place.slot;
        let index = self.expr(builder, state, index)?;
        if builder.func.dfg.value_type(index) != types::I64 {
            return Err("invalid checked packed local index carrier".into());
        }
        let outside = builder.ins().icmp_imm_u(
            IntCC::UnsignedGreaterThanOrEqual,
            index,
            layout.rows() as i64,
        );
        let fail = builder.create_block();
        let read = builder.create_block();
        builder.ins().brif(outside, fail, &[], read, &[]);
        builder.switch_to_block(fail);
        self.emit_fail(builder, PACKED_INDEX_ERROR)?;
        self.emit_test_failure_check(builder, state)?;
        builder
            .ins()
            .trap(TrapCode::user(1).expect("valid trap code"));
        builder.switch_to_block(read);

        let word_ptr = self.module.target_config().pointer_type();
        let base = builder.ins().stack_addr(word_ptr, slot, 0);
        let stride = builder.ins().iconst(types::I64, layout.stride() as i64);
        let offset = builder.ins().imul(index, stride);
        Ok(builder.ins().iadd(base, offset))
    }

    pub(super) fn write_packed_local(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        declaration: u32,
        layout: PackedRecordLayout,
        index: &Expr,
        value: Value,
    ) -> Result<(), String> {
        if builder.func.dfg.value_type(value) != types::I32X4 {
            return Err("invalid checked packed row replacement carrier".into());
        }
        let address = self.packed_row_address(builder, state, declaration, layout, index)?;
        for lane in 0..layout.row_words() {
            let bits = builder.ins().extractlane(value, lane as u8);
            builder.ins().store(
                MemFlagsData::trusted(),
                bits,
                address,
                (lane * std::mem::size_of::<u32>()) as i32,
            );
        }
        Ok(())
    }

    pub(super) fn read_packed_local(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        plan: PackedRecordRead<'_>,
    ) -> Result<Value, String> {
        let layout = plan.layout;
        let address =
            self.packed_row_address(builder, state, plan.declaration, layout, plan.index)?;
        let mut value = zero_value(builder, types::I32X4);
        for lane in 0..layout.row_words() {
            let bits = builder.ins().load(
                types::I32,
                MemFlagsData::trusted(),
                address,
                (lane * std::mem::size_of::<u32>()) as i32,
            );
            value = builder.ins().insertlane(value, bits, lane as u8);
        }
        Ok(value)
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod tests;
