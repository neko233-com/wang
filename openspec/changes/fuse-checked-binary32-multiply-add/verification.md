## Planned narrow gate

- `cargo test --locked --offline -j2 -p wang-core --test checked_binary32_fma`: four independent checks (exact binary32 results, special values and invalid internal carrier, ordered checked descriptor, statically refused wrong arity/width/policy).
- Windows x64 MSVC `cargo test --locked --offline -j2 -p wang-aot --lib fma32::tests::one_local_integer_helper_and_no_float_fma_imports`: one object-only assertion from the exact healthy fixture. It verifies one local definition for both emitted call sites and no fma/fmaf import; no external linker, C rebuild or generated program execution in this assertion. No assertion of machine instruction throughput.
- One default shared CLI from the final clean source, then use only its matching artifacts. Five bounded Jobs for `tests/checked-binary32-fma.test.wang`: source run, build-lib, build-bin, isolated source-free ABI 2 run, and true AMD64 self-linked Win64 PE execution. Each process needs separate output/error EOF, exit status and owned cleanup; preserve raw output. Do not execute any rejected source. Only expected cold banner is allowed.
- Strict OpenSpec scoped to `fuse-checked-binary32-multiply-add` and canonical `foundation` (once if shared with another change).

## Independent stdout oracle

Fourteen unsigned decimal words in LF encoding, 127 bytes, SHA-256 `45A818BA3CDDF98F123F8F60C8C02E4315873337EAFA97A30FD5651AF2682F49`. The class witness asserts the same three ordered one-time evaluations on each fused call, including the invalid numeric combination that produces a valid NaN result.

```text
2826960896
0
1069547521
1069547525
3217031169
2139095039
2139095040
0
2147483648
2
2147483648
2143289344
0
4609434221298057216
```

The first pair distinguishes fused cancellation from ordinary two-step rounding. The next three place a tiny addend on either side of an exact binary32 midpoint, where computing in binary64 first loses the deciding bit. The next pair distinguishes recovery from intermediate overflow. Remaining words cover underflow signs, nearest-even subnormals, signed zero and canonical NaN; the last widens the rounded binary32 result exactly to binary64. The fixture builds its inputs with the existing authorized `Math.Float32FromBits` and observes the words with `Math.Float32ToBits` or `Math.Float64ToBits`.

Not run at this source checkpoint. It does not claim whole-domain exhaustive enumeration, rates, non-Windows qualification, new effect support, or complete P0 numbers.
