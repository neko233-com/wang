## Contract and scope

Simd.Float32x4ToRawBits accepts one concrete float32x4 and returns int32x4. Simd.Float32x4FromRawBits accepts one concrete int32x4 and returns float32x4. Both evaluate the source operand once. Lane i retains the exact 32-bit word, and there is no reordering or numeric conversion. int32x4 is a signed word carrier: a negative result may simply mean bit 31 is set, not that the floating value was arithmetically converted to a negative integer.

The checker resolves the real Simd namespace under its normal module policy. The exact by-value signature excludes erased operands, general as casts, global initialization, and asynchronous contexts. Existing annotations, including @NoAlloc and @Deterministic, do not gain authority. Subsequent arithmetic and numeric observation retain their own policies, including canonicalization where defined.

## Lowering

The VM maps each existing binary32 lane to/from its u32 bit word and its same-width signed carrier. In default Win64 AOT both directions take and return actual packed vector registers and use a single same-width, same-lane-count bitcast. No floating-point operation, temporary buffer, load/store, boxing, allocator or external call is inherent to the intrinsic. A register-class transfer may compile to a no-op or ordinary register moves; physical spills, exact instruction encoding and end-to-end throughput are not promised. No other execution scope is widened.
