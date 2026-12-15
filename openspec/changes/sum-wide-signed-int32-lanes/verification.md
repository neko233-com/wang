# Verification plan

No execution or compilation evidence is recorded yet.

1. Run the `simd_wide_int32_sum` Core integration test (three narrowly selected checks). Confirm exact checked unary SIMD IR and int64 result, wrong scalar/float/erased types and arity denied statically, restricted contexts, and normal Simd module authority. The negative cases only use the checker.
2. Run only `simd::reduction::tests::sum_wide_int32_sign_extends_then_reduces_with_baseline_sse2` for the Win64 AOT structural check. It inspects the complete real live CLIF leaf, one by-value I32X4 input and one I64 output, signed pre-widening, packed additions and single final extraction. It also checks real baseline emitter output, the pair swap instruction tied to its source location, and an authentic AMD64 COFF symbol. No native application runs in this unit.
3. Use the independent signed-tile fixture `tests/simd-int32-tile-total.test.wang` on the checked source VM, in a fresh working directory with only its ABI 2 library, and as an actual default self-linked Win64 PE. The exact independently derived UTF-8/LF oracle is:

```text
-8589934592
8589934588
2147483652
5
1
```

The 38-byte oracle has five LF lines (SHA256 6B12DA124EE6B22E6FC4713106E0B1EC2E44B407B4A459B49914D8AFFC892BC8). The first two totals are four times each signed extreme. The third is 2147483647 + 5, and the fourth is -1 - 1 + 7. The last line is the single eager operand effect. No performance, broader deterministic reduction, hosted/native cross-platform, or effect-admission claim is part of this evidence.
