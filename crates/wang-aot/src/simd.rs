//! Unboxed 128-bit vectors. Wang scalar integers cross the native ABI as i64;
//! reduce only at the lane boundary and sign-extend on extraction.
use super::*;
use cranelift_codegen::ir::Endianness;
use wang_core::value::Int32x4;

pub(super) fn check_type(ty: &Type) -> Result<(), String> {
    if *ty != Type::Int32x4 && ty.contains_int32x4() {
        return Err(format!("AOT cannot store int32x4 in `{ty}`"));
    }
    Ok(())
}

pub(super) fn check_abi(
    builder: &FunctionBuilder,
    value: Value,
    expect_vector: bool,
) -> Result<(), String> {
    if (builder.func.dfg.value_type(value) == types::I32X4) != expect_vector {
        return Err(
            "AOT cannot convert between int32x4 or a value struct and a scalar or boxed slot"
                .into(),
        );
    }
    Ok(())
}

fn signed_lane(builder: &mut FunctionBuilder, vector: Value, index: u8) -> Value {
    let lane = builder.ins().extractlane(vector, index);
    builder.ins().sextend(types::I64, lane)
}

impl AotCompiler<'_> {
    // Current runtime globals and object fields are fixed-width 8-byte slots.
    // Reject before allocating them, even if there is no explicit initializer.
    pub(super) fn check_register_storage(&self) -> Result<(), String> {
        for global in self.program.globals.values() {
            if !self.pruned_modules.contains_key(&global.module)
                && (global.ty.contains_int32x4() || self.is_value_type(&global.ty))
            {
                return Err(format!(
                    "AOT cannot store {} in global `{}`",
                    global.ty, global.key
                ));
            }
        }
        for def in self.program.structs.values() {
            if self.pruned_modules.contains_key(&def.module) {
                continue;
            }
            for (field, ty, _) in &def.fields {
                if ty.contains_int32x4() || self.is_value_type(ty) {
                    return Err(format!(
                        "AOT cannot store {ty} in field `{}.{field}`",
                        def.key
                    ));
                }
            }
        }
        Ok(())
    }

    pub(super) fn reject_vector_args(&self, name: &str, args: &[Expr]) -> Result<(), String> {
        for arg in args {
            if self
                .program
                .types
                .get(arg.id as usize)
                .is_some_and(Type::contains_int32x4)
            {
                return Err(format!("AOT `{name}` cannot accept int32x4 arguments"));
            }
        }
        Ok(())
    }

    pub(super) fn simd_call(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        name: &str,
        args: &[Expr],
    ) -> Result<Value, String> {
        // Even layout queries must evaluate effectful arguments exactly once.
        let values = self.eval_args(builder, state, args)?;
        Ok(match (name, values.as_slice()) {
            ("Simd.Int32x4", [a, b, c, d]) => {
                let lanes = [*a, *b, *c, *d].map(|v| builder.ins().ireduce(types::I32, v));
                let mut vector = builder.ins().splat(types::I32X4, lanes[0]);
                for (index, lane) in lanes.into_iter().enumerate().skip(1) {
                    vector = builder.ins().insertlane(vector, lane, index as u8);
                }
                vector
            }
            ("Simd.Add", [a, b]) => builder.ins().iadd(*a, *b),
            ("Simd.Sub", [a, b]) => builder.ins().isub(*a, *b),
            ("Simd.Mul", [a, b]) => builder.ins().imul(*a, *b),
            ("Simd.Load", [data, offset]) => self.vector_memory(builder, *data, *offset, None)?,
            ("Simd.Store", [data, offset, vector]) => {
                self.vector_memory(builder, *data, *offset, Some(*vector))?
            }
            ("Simd.Lane", [vector, _]) => match args[1].kind {
                ExprKind::Int(index @ 0..=3) => signed_lane(builder, *vector, index as u8),
                _ => return Err("AOT Simd.Lane requires a literal index in 0..3".into()),
            },
            ("Simd.SizeOf", [_]) => builder
                .ins()
                .iconst(types::I64, types::I32X4.bytes() as i64),
            ("Simd.AlignOf", [_]) => builder
                .ins()
                .iconst(types::I64, std::mem::align_of::<Int32x4>() as i64),
            _ => return Err(format!("invalid AOT SIMD call `{name}`")),
        })
    }

    fn vector_memory(
        &mut self,
        builder: &mut FunctionBuilder,
        data: Value,
        offset: Value,
        store: Option<Value>,
    ) -> Result<Value, String> {
        // TWangStr in runtime_types.c: data pointer, byte length, capacity.
        if self.module.target_config().pointer_type() != types::I64 {
            return Err("AOT SIMD memory operations require a 64-bit byte buffer ABI".into());
        }
        let inspect = builder.create_block();
        let invalid = builder.create_block();
        let access = builder.create_block();
        let done = builder.create_block();
        let result_ty = if store.is_some() {
            types::I64
        } else {
            types::I32X4
        };
        builder.append_block_param(done, result_ty);
        let missing = builder.ins().icmp_imm_s(IntCC::Equal, data, 0);
        builder.ins().brif(missing, invalid, &[], inspect, &[]);

        builder.switch_to_block(inspect);
        let ptr = builder.ins().load(types::I64, MemFlagsData::new(), data, 0);
        let len = builder.ins().load(types::I64, MemFlagsData::new(), data, 8);
        let offset32 = builder.ins().ireduce(types::I32, offset);
        let offset = builder.ins().sextend(types::I64, offset32);
        // Unsigned comparison rejects negatives. Subtract from len instead of
        // adding to offset, and guard the subtraction against short buffers.
        let width = builder
            .ins()
            .iconst(types::I64, types::I32X4.bytes() as i64);
        let enough = builder
            .ins()
            .icmp(IntCC::UnsignedGreaterThanOrEqual, len, width);
        let last = builder.ins().isub(len, width);
        let fits = builder
            .ins()
            .icmp(IntCC::UnsignedLessThanOrEqual, offset, last);
        let valid = builder.ins().band(enough, fits);
        let present = builder.ins().icmp_imm_s(IntCC::NotEqual, ptr, 0);
        let valid = builder.ins().band(valid, present);
        builder.ins().brif(valid, access, &[], invalid, &[]);

        builder.switch_to_block(invalid);
        self.emit_fail(
            builder,
            if store.is_some() {
                "Simd.Store: byte range out of bounds"
            } else {
                "Simd.Load: byte range out of bounds"
            },
        )?;
        // wang_fail returns in test mode. Skip the entire memory operation.
        let fallback = zero_value(builder, result_ty);
        builder.ins().jump(done, &[BlockArg::Value(fallback)]);

        builder.switch_to_block(access);
        let address = builder.ins().iadd(ptr, offset);
        // Do not set aligned or notrap: offsets are byte-granular, and the
        // vector access must remain after the complete range check.
        let flags = MemFlagsData::new().with_endianness(Endianness::Little);
        let value = if let Some(vector) = store {
            builder.ins().store(flags, vector, address, 0);
            builder.ins().iconst(types::I64, 0)
        } else {
            builder.ins().load(types::I32X4, flags, address, 0)
        };
        builder.ins().jump(done, &[BlockArg::Value(value)]);
        builder.switch_to_block(done);
        Ok(builder.block_params(done)[0])
    }

    pub(super) fn vector_string(
        &mut self,
        builder: &mut FunctionBuilder,
        vector: Value,
    ) -> Result<Value, String> {
        let mut text = self.make_string(builder, b"int32x4(")?;
        for index in 0..4 {
            let value = signed_lane(builder, vector, index);
            let number =
                self.to_string(builder, value, &Type::Int(wang_core::types::IntTy::I32))?;
            let suffix = self.make_string(builder, if index == 3 { b")" } else { b", " })?;
            for part in [number, suffix] {
                // The accumulator is a fresh string; concat consumes its left argument.
                text = self.string_binary(builder, text, BinOp::Add, part, true)?;
                self.free_rt(builder, part);
            }
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_abi_and_unaligned_memory_compile_to_an_object() {
        let source = r#"
            fn mix(a: int32x4, b: int32x4) -> int32x4 {
                return Simd.Sub(Simd.Mul(a, b), Simd.Add(a, b));
            }
            fn main() {
                let data = Bytes.New(17);
                let v = Simd.Int32x4(1, 2, 3, 4);
                Simd.Store(data, 1, mix(v, v));
                let loaded = Simd.Load(data, 1);
                Io.Println(Simd.Lane(loaded, 0));
                Io.Println(loaded == v);
                Io.Println(loaded);
            }
        "#;
        let build = crate::tests::in_memory_build(source);
        let key = format!("m{}::mix", build.program.entry);
        let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let sig = &compiler.funcs[&key].1;
        assert_eq!(sig.params.len(), 2);
        assert!(sig.params.iter().all(|p| p.value_type == types::I32X4));
        assert_eq!(sig.returns[0].value_type, types::I32X4);
        let (object, _, _) = compiler.compile().unwrap();
        assert!(!object.is_empty());
    }

    #[test]
    fn vector_cannot_be_lowered_to_a_runtime_slot() {
        let ty = Type::List(Box::new(Type::Int32x4));
        assert!(cl_type(&ty).unwrap_err().contains("int32x4"));
        let nested = Type::Map(Box::new(Type::Str), Box::new(ty));
        assert!(cl_type(&nested).unwrap_err().contains("int32x4"));
    }
}
