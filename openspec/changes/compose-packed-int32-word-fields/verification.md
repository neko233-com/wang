## Planned focused proof

1. One locked offline Core executable: cargo test --locked --offline -j2 -p wang-core --test simd_int32_words. Check eight descriptors, eager operand IDs/order, all literal 0..31 by kind, and scope/capability diagnostics without executing rejected Wang.
2. One Win64 compiler-only unit: simd::tests::int32_word_family_lowers_to_baseline_packed_arithmetic. Verify the checked by-value CLIF and true entry-return dataflow separately from the unreachable default stub. Check the actual register-allocated baseline MachInsts for bit logic. Decode the whole machine range tied to each tagged shift (SSE2 66 0F 72, register ModRM /digit and 31). Parse the separate emitted AMD64 object and verify all eight function symbols. This is not external disassembly or a linked program.
3. Use one same-source CLI for five healthy steps: source VM, ABI 2 pack, isolated package-only cold run, stock Win64 self-link and direct new AMD64 PE. Expected ABI 2 capability Simd only, no links. Jobs must be bounded, owned before execution, with both raw EOFs and natural Active=0.
4. Dedicated strict OpenSpec. No canonical validation or old tests implied.

## Independent gold

Source words 80000008/01000701/ffffffff/00000000, masks 80000000/00000f00/00ff0000/000000ff, replacement 00000000/00000300/00550000/00000081. Packed result 00000008/01000301/ff55ffff/00000081; only lanes 0 and 2 contain bit 3 (bitmap 5). Assert-only count zero preserves every word. Count 31 distinguishes logical from arithmetic fill and discards high bits when shifting left. Trace 1234567 witnesses single left-to-right operand evaluation. Whole-lane Select remains independent.

Expected stdout: **30 LF lines, 179 bytes**, SHA-256 F5026E2A354F2ED40DAA2509F87696FA6387F509113D5C2643633A551354DB43. Its signed lane observations do not use float bits or reinterpretation.

```text
8
16777985
-11141121
129
5
-2147483640
16779009
-1
129
-2147483640
16778241
-5570561
129
2147483639
-16779010
0
-1
-2147483648
-2147483648
0
-2147483648
1
1
0
0
-1
-1
0
0
1234567
```

Source only. No Cargo, CLI, PE, strict validator, benchmark, dynamic counts or full P0 claim.
