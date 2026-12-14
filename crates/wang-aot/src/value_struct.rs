//! Small immutable Wang structs are values, never pointers to WangObj.
//! The internal call ABI uses one vector register. Only the first layout.size
//! bytes are payload: e.g. three float32 fields occupy bytes 0..12, not 0..16.
//! The unused register lanes stay zero and are not part of the data layout.
use super::*;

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
            let raw = self.expr(builder, state, init.expression)?;
            let source = builder.func.dfg.value_type(raw);
            let words = slot.words();
            let bits = match slot.kind {
                ValueFieldKind::Record if source == types::I32X4 => {
                    for (child, outer) in words.enumerate() {
                        let bits = builder.ins().extractlane(raw, child as u8);
                        packed = builder.ins().insertlane(packed, bits, outer as u8);
                    }
                    continue;
                }
                ValueFieldKind::Int32 if source == types::I64 => {
                    builder.ins().ireduce(types::I32, raw)
                }
                ValueFieldKind::Float32 => {
                    let float = match source {
                        types::F64 => builder.ins().fdemote(types::F32, raw),
                        // The checker also accepts an integer literal here.
                        types::I64 => builder.ins().fcvt_from_sint(types::F32, raw),
                        _ => {
                            return Err(format!(
                                "invalid float32 initializer for `{key}.{}`",
                                init.name
                            ))
                        }
                    };
                    builder
                        .ins()
                        .bitcast(types::I32, MemFlagsData::new(), float)
                }
                _ => return Err(format!("unsupported AOT value field `{key}.{}`", init.name)),
            };
            packed = builder.ins().insertlane(packed, bits, words.start as u8);
        }
        Ok(packed)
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
        let words = slot.words();
        if matches!(slot.kind, ValueFieldKind::Record) {
            let mut child = zero_value(builder, types::I32X4);
            for (dest, source) in words.enumerate() {
                let bits = builder.ins().extractlane(packed, source as u8);
                child = builder.ins().insertlane(child, bits, dest as u8);
            }
            return Ok(child);
        }
        let bits = builder.ins().extractlane(packed, words.start as u8);
        match slot.kind {
            ValueFieldKind::Int32 => Ok(builder.ins().sextend(types::I64, bits)),
            ValueFieldKind::Float32 => {
                let float = builder.ins().bitcast(types::F32, MemFlagsData::new(), bits);
                Ok(builder.ins().fpromote(types::F64, float))
            }
            ValueFieldKind::Record => unreachable!(),
        }
    }
}
