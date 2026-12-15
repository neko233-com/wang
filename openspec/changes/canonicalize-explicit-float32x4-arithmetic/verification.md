## Planned targeted gate

1. On exact source, run only the three new pure tests in cargo test --locked --offline -j2 -p wang-core --test simd_float32_canonical. Check bit-rule boundaries, checked eager argument/return carriers, module policy and static refusals. No invalid Wang program is run.
2. Run one scoped AOT Rust unit: simd::tests::canonical_float_math_lowers_to_packed_word_selection_without_changing_plain_math. Check the real CLIF chain from each packed arithmetic result through both masks and the returned vector, constants independently written as bit patterns, two actual packed operations for a multiply/add cascade, zero canonicalization for ordinary operations, no scalar lane transport or runtime calls, then emit and parse an actual AMD64 object. No native program is linked or executed in this unit.
3. Use one frozen default CLI for five healthy jobs: source run, package, isolated source-free ABI 2 run, default Win64 build-bin --no-plugins and direct execution of that newly linked AMD64 PE. Package must contain one unchanged source file, no links and exactly the Simd wire capability. Only the normal cold install banner should reach stderr. Capture both EOFs, root status and natural zero for each owned BeforeExecution Job.
4. Validate only this change strictly. Coordinate affected canonical specification centrally if needed.

## Independent gold

The fixture constructs and inspects raw words through existing checked, in-bounds unaligned byte windows. It does not use Float32ToBits. The independent output covers signed signaling/quiet NaNs, swapped arithmetic inputs, both infinity cancellation and zero multiplied by infinity, signed zero, smallest-subnormal doubling, overflow, packed multiply followed by separately rounded add, and byte-for-byte exact raw selection from the still-live originals. The final 1234 records the two selected eager calls' source-order evaluation. The separate multiply/add counterexample uses (1+2^-23)(1-2^-24)-1: the separate result is positive zero; a fused result is a nonzero finite word (0x337ffffe).

Expected raw stdout: 25 LF lines, 233 bytes, SHA-256 922462D4B125FE1E42C7FEB44C63B377F1FDEFE267CAB93CDE9F434F3514F6FC.

```text
2143289344
2143289344
2143289344
2147483648
2143289344
2143289344
2143289344
2147483648
2143289344
2147483648
2
4286578688
2143289344
2143289344
4286578688
0
0
1065353216
2
2139095040
4286653253
4290917462
4286578688
2147483648
1234
```

Source and plan only. No compiler, CLI, sample or OpenSpec gate has run. Existing SoA reduction order, explicit Math.Fma32, ordinary floating behavior, custom FP environments, other native platforms and broad determinism are outside this receipt.
