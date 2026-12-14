//! Physical Win64-capable carrier for a checked split-u64 sum. This is not
//! a Wang vector: only typed sum lowering can construct or decode it.
use super::*;
use wang_core::types::SumCarrier;

pub(super) fn uses_carrier(ty: &Type) -> bool {
    ty.direct_inline_sum()
        .is_some_and(|layout| layout.carrier() == SumCarrier::SplitU64)
}

// Reuse the established 128-bit local-call carrier. Canonical lanes are the
// low and high payload words, an independent presence flag, and zero.
pub(super) fn pack(builder: &mut FunctionBuilder, payload: Option<Value>) -> Value {
    let zero = builder.ins().iconst(types::I32, 0);
    let mut value = builder.ins().splat(types::I32X4, zero);
    if let Some(payload) = payload {
        let shift = builder.ins().iconst(types::I64, 32);
        let upper = builder.ins().ushr(payload, shift);
        let lo = builder.ins().ireduce(types::I32, payload);
        let hi = builder.ins().ireduce(types::I32, upper);
        let present = builder.ins().iconst(types::I32, 1);
        value = builder.ins().insertlane(value, lo, 0);
        value = builder.ins().insertlane(value, hi, 1);
        value = builder.ins().insertlane(value, present, 2);
    }
    value
}

pub(super) fn tag(builder: &mut FunctionBuilder, value: Value) -> Value {
    builder.ins().extractlane(value, 2)
}

pub(super) fn payload(builder: &mut FunctionBuilder, value: Value) -> Value {
    let lo = builder.ins().extractlane(value, 0);
    let hi = builder.ins().extractlane(value, 1);
    let lo = builder.ins().uextend(types::I64, lo);
    let hi = builder.ins().uextend(types::I64, hi);
    let shift = builder.ins().iconst(types::I64, 32);
    let hi = builder.ins().ishl(hi, shift);
    builder.ins().bor(hi, lo)
}

pub(super) fn compare(builder: &mut FunctionBuilder, lhs: Value, rhs: Value, eq: bool) -> Value {
    let lanes_equal = builder.ins().icmp(IntCC::Equal, lhs, rhs);
    let equal = builder.ins().vall_true(lanes_equal);
    if eq {
        equal
    } else {
        builder.ins().icmp_imm_s(IntCC::Equal, equal, 0)
    }
}
