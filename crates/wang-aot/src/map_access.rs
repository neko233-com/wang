use super::*;
use cranelift_codegen::ir::TrapCode;
use wang_core::ir::{MapAccessOp, MAP_KEY_PREFIX, MAP_KEY_SUFFIX};

impl AotCompiler<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn checked_map_access(
        &mut self, builder: &mut FunctionBuilder, state: &FnState, receiver: Value,
        key: Value, key_ty: &Type, value_ty: &Type, op: MapAccessOp, key_temporary: bool,
    ) -> Result<Value, String> {
        let slot = self.slot_from_value(builder, key, key_ty);
        let tag = builder.ins().iconst(types::I64, Self::slot_tag(key_ty));
        let present = self.call_runtime(builder, self.runtime.map_has, &[receiver, slot, tag])
            .ok_or("AOT checked Map membership returned no flag")?;
        let present = builder.ins().icmp_imm_s(IntCC::NotEqual, present, 0);
        let ready = builder.create_block();
        let missing = builder.create_block();
        builder.ins().brif(present, ready, &[], missing, &[]);

        builder.switch_to_block(missing);
        // Only the failure edge materializes diagnostic text. A string key
        // is borrowed while appending; all formatting temporaries are owned.
        let display = self.to_string(builder, key, key_ty)?;
        let prefix = self.make_string(builder, MAP_KEY_PREFIX.as_bytes())?;
        let middle = self.string_binary(builder, prefix, BinOp::Add, display, true)?;
        if key_ty != &Type::Str { self.free_rt(builder, display); }
        if key_temporary { self.free_rt(builder, key); }
        let suffix = self.make_string(builder, MAP_KEY_SUFFIX.as_bytes())?;
        let message = self.concat_owned_text(builder, middle, suffix)?;
        let hook = if state.fallible_task_frame { self.runtime.task_panic_str } else { self.runtime.panic_str };
        // The existing string wrappers use byte length, not NUL termination.
        self.call_runtime(builder, hook, &[message]);
        self.free_rt(builder, message);
        self.emit_task_failure_check(builder, state)?;
        self.emit_test_failure_check(builder, state)?;
        builder.ins().trap(TrapCode::unwrap_user(1));

        builder.switch_to_block(ready);
        let reader = match op {
            MapAccessOp::Get => self.runtime.map_get,
            MapAccessOp::Remove => self.runtime.map_remove,
        };
        let value = self.call_runtime(builder, reader, &[receiver, slot, tag])
            .ok_or("AOT checked Map access returned no slot")?;
        if key_temporary { self.free_rt(builder, key); }
        Ok(self.value_from_slot(builder, value, value_ty))
    }
}
