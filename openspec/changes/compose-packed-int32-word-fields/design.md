## One typed packed word family

- Logic accepts only concrete int32x4 slots, evaluated once in source order. Res::Simd and Call::operands provide the shared checked descriptor and eager values.
- Static shifts use one private checked count in 0..=31. The literal has source type int32 but is not an executed operand. Left shift truncates to 32 bits; logical right fills with zero; arithmetic right propagates the original sign bit. Zero preserves the word. Counts are not wrapped or clamped.
- BitSelectInt32(mask, yes, no) selects individual bits: (mask & yes) | (~mask & no). SelectInt32 and MaskBits still follow each lane's zero/nonzero rule.
- The VM works with four 32-bit words. AOT uses I32X4 instructions and scalar immediates with the pinned Cranelift SSE2 paths: PAND/POR/PXOR, PAND/PANDN/POR for independent arbitrary bit selection, and PSLLD/PSRLD/PSRAD for packed immediate shifts. No extraction into scalar scratch, buffer allocation or boxed value is required. Count zero may lower to identity; no exact host-feature encoding or performance is promised.
- No float input, conversion or rounding. Existing explicit raw transport, canonical Float32 operations, ordinary float arithmetic and comparison are unchanged. These integer operations do not normalize any IEEE bit pattern a caller intentionally handles through a separate explicit raw transport.

## Call sites and boundaries

Existing SoA Int32Table.load4/store4 already moves four contiguous row words for a flags kernel. The register operations require no edits to storage APIs and do not demonstrate adoption by an existing game. Binary.xor_bytes is unchanged; a later vectorized implementation must preserve its equal-length, allocation and scalar suffix behavior. No changes to ordinary memory access, tails, scalar operators, async, global initializer, Hosted or annotations such as NoAlloc and Deterministic.
