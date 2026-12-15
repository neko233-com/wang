## Checked contract

The two explicit operations resolve only through the checked Simd namespace. They both take two concrete float32x4 operands, evaluated once in source order, and return float32x4 by value. The checker rejects global and async introduction and does not grant annotation or task authority. Ordinary operations retain their prior implementation and current annotation eligibility.

Each operation does its own binary32 rounding in the existing default floating-point environment. An output word is NaN exactly when its signless magnitude exceeds 0x7f800000; replace it with 0x7fc00000. Keep every other output word unchanged. This defines the bits for arithmetic-created NaNs as well as incoming NaN payloads without choosing either input's payload. It does not reinterpret a raw load, move, selection or store, does not normalize ordinary AddFloat32 or MulFloat32, and does not fuse multiply followed by add. It does not promise behavior in a user-modified host floating-point environment.

## Two paths, one bit rule

The VM rounds each f32 arithmetic lane, takes the result word and applies the shared bit rule. Default Win64 AOT emits one F32X4 arithmetic operation, views that register as I32X4, clears the sign bits, uses one signed packed comparison of the nonnegative magnitudes and bit-selects canonical NaN or original word before viewing it as F32X4 again. The lowering adds no helper call, boxing or allocation and needs no new ISA feature. This implementation property is not a proof that the new operations are admitted into @NoAlloc or @Deterministic. No new C or runtime asset is used.
