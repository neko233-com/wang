//! Small immutable Wang structs are values, never pointers to WangObj.
//! The internal call ABI uses one vector register. Only the first layout.size
//! bytes are payload: e.g. three float32 fields occupy bytes 0..12, not 0..16.
//! The unused register lanes stay zero and are not part of the data layout.
use super::*;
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

    fn register_layout(&self, key: &str) -> Result<ValueLayout, String> {
        let def = self
            .program
            .structs
            .get(key)
            .ok_or("missing value struct definition")?;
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
        key: &str,
        fields: &[(String, Expr)],
    ) -> Result<Value, String> {
        let layout = self.register_layout(key)?;
        if fields.len() != layout.fields.len() {
            return Err(format!("AOT value struct `{key}` requires all fields"));
        }
        let mut packed = zero_value(builder, types::I32X4);
        // Initializers can have side effects. Evaluate once in declaration
        // order even if the literal was written in a different order.
        for field in &layout.fields {
            let (_, init) = fields
                .iter()
                .find(|(name, _)| name == &field.name)
                .ok_or_else(|| format!("AOT missing field `{key}.{}`", field.name))?;
            let raw = self.expr(builder, state, init)?;
            let source = builder.func.dfg.value_type(raw);
            let bits = match self.struct_field_type(key, &field.name) {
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
        key: &str,
        name: &str,
    ) -> Result<Value, String> {
        let layout = self.register_layout(key)?;
        let field = layout
            .fields
            .iter()
            .find(|field| field.name == name)
            .ok_or_else(|| format!("AOT missing field `{key}.{name}`"))?;
        let bits = builder.ins().extractlane(packed, (field.offset / 4) as u8);
        match self.struct_field_type(key, name) {
            Type::Int(IntTy::I32) => Ok(builder.ins().sextend(types::I64, bits)),
            Type::Float(FloatTy::F32) => {
                let float = builder.ins().bitcast(types::F32, MemFlagsData::new(), bits);
                Ok(builder.ins().fpromote(types::F64, float))
            }
            _ => Err(format!("unsupported AOT value field `{key}.{name}`")),
        }
    }
}
