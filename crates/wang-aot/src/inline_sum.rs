//! The private native carriers of checked inline sums. Only typed sum arms
//! may pack or decode them; the split shape is not a Wang vector.
use super::*;
use wang_core::types::{InlineSum, InlineVariant, SumCarrier, SumPayload};

pub(super) fn register(layout: InlineSum) -> ClTy {
    match layout.carrier() {
        SumCarrier::Packed { .. } | SumCarrier::RcNiche => ClTy::I64,
        SumCarrier::SplitU64 => ClTy::I32x4,
    }
}

pub(super) fn uses_split_carrier(ty: &Type) -> bool {
    ty.direct_inline_sum()
        .is_some_and(|layout| layout.carrier() == SumCarrier::SplitU64)
}

pub(super) fn pack(
    builder: &mut FunctionBuilder,
    layout: InlineSum,
    variant: InlineVariant,
    payload: Option<Value>,
) -> Result<Value, String> {
    if layout.family() != variant.family() {
        return Err("AOT invalid checked inline-sum variant".into());
    }
    if layout.owns_rc() {
        return match (variant, payload) {
            (InlineVariant::None, None) => Ok(builder.ins().iconst(types::I64, 0)),
            _ => Err("AOT an owned Some requires Weak.Upgrade".into()),
        };
    }
    let bits = match (layout.payload(variant), payload) {
        (None, None) => builder.ins().iconst(types::I64, 0),
        (Some(codec), Some(value)) => {
            let wide = match builder.func.dfg.value_type(value) {
                types::I64 => value,
                types::I8 if codec == SumPayload::Bool => builder.ins().uextend(types::I64, value),
                _ => return Err("AOT invalid checked inline-sum payload register".into()),
            };
            builder.ins().band_imm_u(wide, codec.mask() as i64)
        }
        _ => return Err("AOT invalid checked inline-sum payload".into()),
    };
    Ok(match layout.carrier() {
        SumCarrier::Packed { .. } => {
            let tag = builder.ins().iconst(types::I64, layout.tag(variant) as i64);
            builder.ins().bor(tag, bits)
        }
        SumCarrier::SplitU64 => pack_split(builder, bits, variant.is_high_tag()),
        SumCarrier::RcNiche => unreachable!("owned Some is produced only by weak upgrade"),
    })
}

// The existing private 128-bit call carrier contains the low and high
// payload words, an independent variant bit, and a canonical zero lane.
fn pack_split(builder: &mut FunctionBuilder, bits: Value, high_tag: bool) -> Value {
    let zero = builder.ins().iconst(types::I32, 0);
    let mut value = builder.ins().splat(types::I32X4, zero);
    let shift = builder.ins().iconst(types::I64, 32);
    let upper = builder.ins().ushr(bits, shift);
    let lo = builder.ins().ireduce(types::I32, bits);
    let hi = builder.ins().ireduce(types::I32, upper);
    let tag = builder.ins().iconst(types::I32, i64::from(high_tag));
    value = builder.ins().insertlane(value, lo, 0);
    value = builder.ins().insertlane(value, hi, 1);
    builder.ins().insertlane(value, tag, 2)
}

pub(super) fn is_variant(
    builder: &mut FunctionBuilder,
    layout: InlineSum,
    value: Value,
    variant: InlineVariant,
) -> Value {
    debug_assert_eq!(layout.family(), variant.family());
    if layout.owns_rc() {
        let cc = if variant == InlineVariant::None { IntCC::Equal } else { IntCC::NotEqual };
        return builder.ins().icmp_imm_s(cc, value, 0);
    }
    let (tag, expected) = match layout.carrier() {
        SumCarrier::Packed { tag_mask } => {
            let tag = builder.ins().band_imm_u(value, tag_mask as i64);
            (tag, layout.tag(variant) as i64)
        }
        SumCarrier::SplitU64 => (
            builder.ins().extractlane(value, 2),
            i64::from(variant.is_high_tag()),
        ),
        SumCarrier::RcNiche => unreachable!("the checked pointer niche is tested directly"),
    };
    builder.ins().icmp_imm_s(IntCC::Equal, tag, expected)
}

/// Decode the checked variant's typed scalar only on that variant's branch.
pub(super) fn payload(
    builder: &mut FunctionBuilder,
    layout: InlineSum,
    value: Value,
    variant: InlineVariant,
) -> Result<(Value, SumPayload), String> {
    let codec = layout
        .payload(variant)
        .ok_or("AOT checked sum variant has no payload")?;
    let raw = match layout.carrier() {
        SumCarrier::Packed { .. } => value,
        SumCarrier::SplitU64 => split_payload(builder, value),
        SumCarrier::RcNiche => return Err("a retained handle is not a scalar payload".into()),
    };
    let typed = if codec == SumPayload::Bool {
        let bit = builder.ins().band_imm_u(raw, 1);
        builder.ins().ireduce(types::I8, bit)
    } else {
        AotCompiler::normalize_number(builder, raw, &codec.ty())
    };
    Ok((typed, codec))
}

fn split_payload(builder: &mut FunctionBuilder, value: Value) -> Value {
    let lo = builder.ins().extractlane(value, 0);
    let hi = builder.ins().extractlane(value, 1);
    let lo = builder.ins().uextend(types::I64, lo);
    let hi = builder.ins().uextend(types::I64, hi);
    let shift = builder.ins().iconst(types::I64, 32);
    let hi = builder.ins().ishl(hi, shift);
    builder.ins().bor(hi, lo)
}

pub(super) fn compare_split(
    builder: &mut FunctionBuilder,
    lhs: Value,
    rhs: Value,
    eq: bool,
) -> Value {
    let lanes_equal = builder.ins().icmp(IntCC::Equal, lhs, rhs);
    let equal = builder.ins().vall_true(lanes_equal);
    if eq {
        equal
    } else {
        builder.ins().icmp_imm_s(IntCC::Equal, equal, 0)
    }
}
