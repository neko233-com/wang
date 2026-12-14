//! Small immutable Wang structs are values, never pointers to WangObj.
//! The internal call ABI uses one vector register. Only the first layout.size
//! bytes are payload: e.g. three float32 fields occupy bytes 0..12, not 0..16.
//! The unused register lanes stay zero and are not part of the data layout.
use super::*;
use wang_core::checker::StructDef;
use wang_core::layout::{value_layout, ValueLayout};
use wang_core::types::{FloatTy, IntTy};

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

    fn register_layout(&self, def: &StructDef) -> Result<ValueLayout, String> {
        let key = &def.key;
        let layout = value_layout(def)?;
        // Do not silently reinterpret a future layout as four packed words.
        if !(1..=4).contains(&layout.fields.len())
            || layout.fields.len() != def.fields.len()
            || layout.align != 4
            || layout.size != 4 * layout.fields.len() as u32
            || layout.fields.iter().enumerate().any(|(i, field)| {
                field.offset != 4 * i as u32 || field.size != 4 || field.align != 4
            })
        {
            return Err(format!(
                "AOT cannot represent the layout of value struct `{key}`"
            ));
        }
        Ok(layout)
    }

    pub(super) fn value_literal(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        plan: ConstructorPlan<'_>,
    ) -> Result<Value, String> {
        let key = &plan.definition.key;
        let layout = self.register_layout(plan.definition)?;
        let mut packed = zero_value(builder, types::I32X4);
        for init in plan.initializers() {
            let init = init?;
            let field = layout.fields.get(init.index).filter(|field| field.name == init.name)
                .ok_or_else(|| format!("AOT incompatible layout for `{key}.{}`", init.name))?;
            let raw = self.expr(builder, state, init.expression)?;
            let source = builder.func.dfg.value_type(raw);
            let bits = match init.ty {
                Type::Int(IntTy::I32) if source == types::I64 => {
                    builder.ins().ireduce(types::I32, raw)
                }
                Type::Float(FloatTy::F32) => {
                    let float = match source {
                        types::F64 => builder.ins().fdemote(types::F32, raw),
                        // The checker also accepts an integer literal here.
                        types::I64 => builder.ins().fcvt_from_sint(types::F32, raw),
                        _ => {
                            return Err(format!(
                                "invalid float32 initializer for `{key}.{}`",
                                field.name
                            ))
                        }
                    };
                    builder
                        .ins()
                        .bitcast(types::I32, MemFlagsData::new(), float)
                }
                _ => {
                    return Err(format!(
                        "unsupported AOT value field `{key}.{}`",
                        field.name
                    ))
                }
            };
            packed = builder
                .ins()
                .insertlane(packed, bits, (field.offset / 4) as u8);
        }
        Ok(packed)
    }

    pub(super) fn value_field(
        &self,
        builder: &mut FunctionBuilder,
        packed: Value,
        definition: &StructDef,
        name: &str,
        slot: FieldSlot<'_>,
    ) -> Result<Value, String> {
        let key = &definition.key;
        let layout = self.register_layout(definition)?;
        let field = layout
            .fields
            .get(slot.index)
            .filter(|field| field.name == name)
            .ok_or_else(|| format!("AOT missing field `{key}.{name}`"))?;
        let bits = builder.ins().extractlane(packed, (field.offset / 4) as u8);
        match slot.value_kind() {
            Some(ValueFieldKind::Int32) => Ok(builder.ins().sextend(types::I64, bits)),
            Some(ValueFieldKind::Float32) => {
                let float = builder.ins().bitcast(types::F32, MemFlagsData::new(), bits);
                Ok(builder.ins().fpromote(types::F64, float))
            }
            _ => Err(format!("unsupported AOT value field `{key}.{name}`")),
        }
    }
}
