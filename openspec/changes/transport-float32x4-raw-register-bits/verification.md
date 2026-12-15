## Planned focused gate

1. Three core tests under cargo test --locked --offline -j2 -p wang-core --test simd_float32_raw_bits: check unary concrete result/argument and eager identity, static type/scope refusals without executing Wang, and Simd authorization.
2. One default Win64 AMD64 structural unit, simd::tests::float32_raw_bits_use_one_packed_bitcast_with_no_memory_or_float_operation. Check actual by-value signatures and an exact entry block bitcast linked from the argument to the return, no other reachable instructions. Match only the known FnState default-return stub with no predecessor, prove it is unreachable, and verify its entire typed zero construction. Emit and parse actual x86-64 COFF with both compiled function symbols; no linking or application execution in this unit.
3. Use one frozen default CLI for the same healthy fixture in source VM, build-lib, isolated cold ABI 2 VM with no adjacent loose source, build-bin --no-plugins, and direct execution of that newly linked AMD64 PE. ABI 2 must contain one unchanged module, no links and exactly Simd as the serialized capability. Observe both streams and verified natural process-tree drain in distinct bounded BeforeExecution Jobs.
4. Dedicated strict: transport-float32x4-raw-register-bits. Canonical scope coordinated separately, not assumed run here.

## Independent gold

The first direction starts with integer lane literals and uses only an existing raw float vector store afterwards, with bound and prefix/suffix byte checks. The second direction starts with different external byte words and uses checked integer lanes and a real integer mask afterwards. These are not a round trip through the new pair. A negative signaling NaN and a different positive quiet NaN detect any accidental canonicalization. Signed zero, positive and negative subnormals, finite bits and both infinity signs preserve their words. Output 10 is the independent sign mask (lanes 1 and 3); 12 is the one-evaluation trace.

Expected: **10 LF lines, 84 bytes**, SHA-256 95311E9204DDA9F3F2C28AF2A3303BFF51CDE40AC21CA975308E372FBAE1423A.

```text
2147483648
1
4286653253
2139095040
2143564304
-8388608
1065353217
-2147483647
10
12
```

Source and plan only; no compiler, CLI, sample or validation has run. No claim about broad determinism, FP arithmetic, task/proof scope, custom environments, performance beyond the specific lowering, or unmeasured native targets.
