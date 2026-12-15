//! Small immutable Wang structs are values, never pointers to WangObj.
//! The internal call ABI uses one vector register. Only the first layout.size
//! bytes are payload: e.g. three float32 fields occupy bytes 0..12, not 0..16.
//! Unused lanes stay zero. Natural alignment holes and tail padding inside
//! layout.size are zero too; no address into this carrier is exposed.
use super::*;
use cranelift_codegen::ir::TrapCode;
use wang_core::layout::ValueSlot;

impl AotCompiler<'_> {
    pub(super) fn is_value_key(&self, key: &str) -> bool {
        self.program
            .structs
            .get(key)
            .is_some_and(|def| def.is_value)
    }

    pub(super) fn is_value_type(&self, ty: &Type) -> bool {
        matches!(ty, Type::Struct(key) if self.is_value_key(key))
    }

    pub(super) fn register_type(&self, ty: &Type) -> Result<Option<ClTy>, String> {
        if self.is_value_type(ty) {
            return Ok(Some(ClTy::I32x4));
        }
        cl_type(ty)
    }

    pub(super) fn value_literal(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        plan: ConstructorPlan<'_>,
    ) -> Result<Value, String> {
        let key = &plan.definition.key;
        let mut packed = zero_value(builder, types::I32X4);
        for init in plan.initializers() {
            let init = init?;
            let slot = init
                .register
                .ok_or_else(|| format!("AOT missing checked slot for `{key}.{}`", init.name))?;
            if let Some(elements) = init.fixed_elements()? {
                for (element, expr) in elements {
                    let value = self.expr(builder, state, expr)?;
                    packed = Self::insert_part(builder, packed, element, value)?;
                }
                continue;
            }
            let raw = self.expr(builder, state, init.expression)?;
            packed = Self::insert_part(builder, packed, slot, raw)
                .map_err(|err| format!("{err} for `{key}.{}`", init.name))?;
        }
        Ok(packed)
    }

    fn insert_part(
        builder: &mut FunctionBuilder,
        mut packed: Value,
        slot: ValueSlot,
        raw: Value,
    ) -> Result<Value, String> {
        let words = slot.words();
        if matches!(slot.kind, ValueFieldKind::Record) {
            if builder.func.dfg.value_type(raw) != types::I32X4 {
                return Err("AOT expected checked record field".into());
            }
            for (child, outer) in words.enumerate() {
                let bits = builder.ins().extractlane(raw, child as u8);
                packed = builder.ins().insertlane(packed, bits, outer as u8);
            }
            return Ok(packed);
        }
        if matches!(slot.kind, ValueFieldKind::Int64 | ValueFieldKind::UInt64) {
            if builder.func.dfg.value_type(raw) != types::I64 || words.len() != 2 {
                return Err("AOT expected a checked 64-bit integer field".into());
            }
            let shift = builder.ins().iconst(types::I64, 32);
            let upper = builder.ins().ushr(raw, shift);
            let lo = builder.ins().ireduce(types::I32, raw);
            let hi = builder.ins().ireduce(types::I32, upper);
            let lane = words.start as u8;
            packed = builder.ins().insertlane(packed, lo, lane);
            return Ok(builder.ins().insertlane(packed, hi, lane + 1));
        }
        let bits = Self::pack_record_scalar(builder, raw, slot.kind)?;
        Ok(builder.ins().insertlane(packed, bits, words.start as u8))
    }

    fn pack_record_scalar(
        builder: &mut FunctionBuilder,
        raw: Value,
        kind: ValueFieldKind,
    ) -> Result<Value, String> {
        let source = builder.func.dfg.value_type(raw);
        match kind {
            ValueFieldKind::Int32 | ValueFieldKind::UInt32 if source == types::I64 => {
                Ok(builder.ins().ireduce(types::I32, raw))
            }
            ValueFieldKind::Float32 => {
                let float = match source {
                    types::F64 => builder.ins().fdemote(types::F32, raw),
                    // The checker also accepts an integer literal here.
                    types::I64 => builder.ins().fcvt_from_sint(types::F32, raw),
                    _ => return Err("invalid float32 initializer".into()),
                };
                Ok(builder
                    .ins()
                    .bitcast(types::I32, MemFlagsData::new(), float))
            }
            _ => Err("invalid scalar value field".into()),
        }
    }

    pub(super) fn value_field(
        &self,
        builder: &mut FunctionBuilder,
        packed: Value,
        member: CheckedMember<'_, '_>,
    ) -> Result<Value, String> {
        let slot = member.record_slot().ok_or_else(|| {
            format!(
                "AOT missing checked value field `{}.{}`",
                member.definition.key, member.name
            )
        })?;
        self.value_part(builder, packed, slot)
    }

    pub(super) fn read_dynamic_fixed_field(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        plan: DynamicFixedFieldIndex<'_>,
    ) -> Result<Value, String> {
        // Retain the by-value receiver, not a pointer to its storage, while
        // evaluating the index. A call in either operand executes once.
        let packed = self.expr(builder, state, plan.receiver)?;
        let index = self.expr(builder, state, plan.index)?;
        if builder.func.dfg.value_type(index) != types::I64 {
            return Err("invalid checked inline field index carrier".into());
        }
        let slots = plan.legal_slots();
        let Some((&first, rest)) = slots.split_first() else {
            return Err("missing checked inline element layout".into());
        };
        let outside = builder.ins().icmp_imm_u(
            IntCC::UnsignedGreaterThanOrEqual, index, slots.len() as i64,
        );
        let fail = builder.create_block();
        let valid = builder.create_block();
        builder.ins().brif(outside, fail, &[], valid, &[]);
        builder.switch_to_block(fail);
        let message = wang_core::ir::PACKED_INDEX_ERROR;
        self.emit_checked_task_failure(builder, state, message)?;
        self.emit_fail(builder, message)?;
        self.emit_test_failure_check(builder, state)?;
        builder.ins().trap(TrapCode::user(1).expect("valid trap code"));
        builder.switch_to_block(valid);

        // Only static, layout-checked slots reach value_part. Merge a scalar
        // or a full nested record value, never a raw address or heap array.
        let mut lane = self.value_part(builder, packed, first)?;
        if rest.is_empty() {
            return Ok(lane);
        }
        let output = builder.func.dfg.value_type(lane);
        let done = builder.create_block();
        builder.append_block_param(done, output);
        for (i, &slot) in rest.iter().enumerate() {
            let next = builder.create_block();
            let selected = builder.ins().icmp_imm_s(IntCC::Equal, index, i as i64);
            builder.ins().brif(selected, done, &[BlockArg::Value(lane)], next, &[]);
            builder.switch_to_block(next);
            lane = self.value_part(builder, packed, slot)?;
            if builder.func.dfg.value_type(lane) != output {
                return Err("inconsistent checked inline element carrier".into());
            }
        }
        builder.ins().jump(done, &[BlockArg::Value(lane)]);
        builder.switch_to_block(done);
        Ok(builder.block_params(done)[0])
    }

    pub(super) fn value_part(
        &self,
        builder: &mut FunctionBuilder,
        packed: Value,
        slot: ValueSlot,
    ) -> Result<Value, String> {
        if builder.func.dfg.value_type(packed) != types::I32X4 {
            return Err("invalid packed record receiver".into());
        }
        let words = slot.words();
        if matches!(slot.kind, ValueFieldKind::Record) {
            let mut child = zero_value(builder, types::I32X4);
            for (dest, source) in words.enumerate() {
                let bits = builder.ins().extractlane(packed, source as u8);
                child = builder.ins().insertlane(child, bits, dest as u8);
            }
            return Ok(child);
        }
        if matches!(slot.kind, ValueFieldKind::Int64 | ValueFieldKind::UInt64) {
            if words.len() != 2 {
                return Err("invalid packed 64-bit integer field width".into());
            }
            let lane = words.start as u8;
            let lo = builder.ins().extractlane(packed, lane);
            let hi = builder.ins().extractlane(packed, lane + 1);
            let lo = builder.ins().uextend(types::I64, lo);
            let hi = builder.ins().uextend(types::I64, hi);
            let shift = builder.ins().iconst(types::I64, 32);
            let upper = builder.ins().ishl(hi, shift);
            return Ok(builder.ins().bor(upper, lo));
        }
        if words.len() != 1 {
            return Err("invalid packed record scalar".into());
        }
        let bits = builder.ins().extractlane(packed, slot.words().start as u8);
        match slot.kind {
            ValueFieldKind::Int32 => Ok(builder.ins().sextend(types::I64, bits)),
            ValueFieldKind::UInt32 => Ok(builder.ins().uextend(types::I64, bits)),
            ValueFieldKind::Float32 => {
                let float = builder.ins().bitcast(types::F32, MemFlagsData::new(), bits);
                Ok(builder.ins().fpromote(types::F64, float))
            }
            _ => Err("expected checked scalar field projection".into()),
        }
    }
}
