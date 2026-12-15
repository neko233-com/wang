//! Exact dyadic subset of the checked binary64 Math.Pow call.
use crate::{AotCompiler, RuntimeId};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, BlockArg, InstBuilder, MemFlagsData, Value};
use cranelift_frontend::FunctionBuilder;
use wang_core::ir::{DyadicFloat64Pow as D, F64_INFINITY_BITS, F64_MAGNITUDE_BITS};

impl AotCompiler<'_> {
    pub(super) fn dyadic_float64_pow(
        &mut self,
        builder: &mut FunctionBuilder,
        fallback_id: RuntimeId,
        base: Value,
        power: Value,
    ) -> Result<Value, String> {
        let bits = builder.ins().bitcast(types::I64, MemFlagsData::new(), base);
        let width = builder.ins().iconst(types::I64, D::FRACTION_WIDTH);
        let exponent_bits = builder.ins().band_imm_s(bits, F64_INFINITY_BITS as i64);
        let field = builder.ins().ushr(exponent_bits, width);
        let nonzero = builder.ins().icmp_imm_s(IntCC::NotEqual, field, 0);
        let finite = builder.ins().icmp_imm_s(IntCC::NotEqual, field, D::SPECIAL_EXP_FIELD);
        let normal = builder.ins().band(nonzero, finite);
        let fraction = builder.ins().band_imm_s(bits, D::FRACTION_MASK as i64);
        let dyad = builder.ins().icmp_imm_s(IntCC::Equal, fraction, 0);
        let base_in_domain = builder.ins().band(normal, dyad);

        let power_bits = builder.ins().bitcast(types::I64, MemFlagsData::new(), power);
        let abs_power = builder.ins().band_imm_s(power_bits, F64_MAGNITUDE_BITS as i64);
        let zero_power = builder.ins().icmp_imm_s(IntCC::Equal, abs_power, 0);
        let lower = builder.ins().icmp_imm_u(
            IntCC::UnsignedGreaterThanOrEqual,
            abs_power,
            D::MIN_NONZERO_POWER_BITS as i64,
        );
        let upper = builder.ins().icmp_imm_u(
            IntCC::UnsignedLessThanOrEqual,
            abs_power,
            D::MAX_NONZERO_POWER_BITS as i64,
        );
        let nonzero_in_range = builder.ins().band(lower, upper);
        let power_in_range = builder.ins().bor(zero_power, nonzero_in_range);
        let eligible = builder.ins().band(base_in_domain, power_in_range);

        let check_integer = builder.create_block();
        let exact = builder.create_block();
        let fallback = builder.create_block();
        let done = builder.create_block();
        let result = builder.append_block_param(done, types::F64);
        builder.ins().brif(eligible, check_integer, &[], fallback, &[]);

        builder.switch_to_block(check_integer);
        let zero = builder.ins().iconst(types::I64, 0);
        let min_power = builder.ins().iconst(types::I64, D::MIN_NONZERO_POWER_BITS as i64);
        let decode = builder.ins().select(zero_power, min_power, abs_power);
        let power_field = builder.ins().ushr(decode, width);
        let shift_base = builder.ins().iconst(types::I64, D::POWER_SHIFT_BASE);
        // The guarded decode value is in [1, 2048]. Its unbiased exponent is
        // 0..11, so both shifts receive 41..52, including the signed-zero path.
        let power_shift = builder.ins().isub(shift_base, power_field);
        let fraction = builder.ins().band_imm_s(decode, D::FRACTION_MASK as i64);
        let implicit = builder.ins().iconst(types::I64, D::IMPLICIT_BIT as i64);
        let significand = builder.ins().bor(fraction, implicit);
        let whole = builder.ins().ushr(significand, power_shift);
        let restored = builder.ins().ishl(whole, power_shift);
        let integral = builder.ins().icmp(IntCC::Equal, restored, significand);
        let power_sign = builder.ins().band_imm_s(power_bits, D::SIGN_BIT as i64);
        let negative = builder.ins().icmp_imm_s(IntCC::NotEqual, power_sign, 0);
        let negated = builder.ins().ineg(whole);
        let signed = builder.ins().select(negative, negated, whole);
        let n = builder.ins().select(zero_power, zero, signed);
        builder.ins().brif(integral, exact, &[], fallback, &[]);

        builder.switch_to_block(exact);
        // The same bound as the shared evaluator: this signed product
        // is reached only for a true normal dyad and a proven small integer.
        let base_exp = builder.ins().iadd_imm_s(field, -D::BIAS);
        let k = builder.ins().imul(base_exp, n);
        let under_normal = builder.ins().icmp_imm_s(IntCC::SignedLessThan, k, D::MIN_NORMAL_EXP);
        let overflow = builder.ins().icmp_imm_s(IntCC::SignedGreaterThan, k, D::MAX_NORMAL_EXP);
        let not_normal = builder.ins().bor(under_normal, overflow);

        let one = builder.ins().iconst(types::I64, 1);
        let inf = builder.ins().iconst(types::I64, F64_INFINITY_BITS as i64);
        // Clamp the normal lane before its fixed shift when it is not selected.
        let normal_k = builder.ins().select(not_normal, zero, k);
        let normal_field = builder.ins().iadd_imm_s(normal_k, D::BIAS);
        let normal_bits = builder.ins().ishl(normal_field, width);

        let sub_index = builder.ins().iadd_imm_s(k, -D::MIN_SUBNORMAL_EXP);
        // Unsigned comparison checks both bounds, including negative indices.
        // The actual variable shift always sees 0..51, never a modulo count.
        let is_sub = builder.ins().icmp_imm_u(
            IntCC::UnsignedLessThan,
            sub_index,
            D::FRACTION_WIDTH,
        );
        let shift = builder.ins().select(is_sub, sub_index, zero);
        let sub_bits = builder.ins().ishl(one, shift);
        let sub_or_zero = builder.ins().select(is_sub, sub_bits, zero);
        let finite = builder.ins().select(under_normal, sub_or_zero, normal_bits);
        let magnitude = builder.ins().select(overflow, inf, finite);
        let parity = builder.ins().band_imm_s(n, 1);
        let odd = builder.ins().icmp_imm_s(IntCC::NotEqual, parity, 0);
        let base_sign = builder.ins().band_imm_s(bits, D::SIGN_BIT as i64);
        let sign = builder.ins().select(odd, base_sign, zero);
        let word = builder.ins().bor(sign, magnitude);
        let value = builder.ins().bitcast(types::F64, MemFlagsData::new(), word);
        builder.ins().jump(done, &[BlockArg::Value(value)]);

        builder.switch_to_block(fallback);
        let value = self.call_runtime(builder, fallback_id, &[base, power])
            .ok_or_else(|| "AOT Math.Pow returned no value".to_string())?;
        builder.ins().jump(done, &[BlockArg::Value(value)]);
        builder.switch_to_block(done);
        Ok(result)
    }
}
