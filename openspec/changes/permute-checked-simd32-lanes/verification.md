## Planned focused gate

1. Run only cargo test --locked --offline -j2 -p wang-core --test simd_lane_permutation. Check exactly one typed executable vector operand and four source immediates per kind, full structural validation of all 256 literal maps without executing Wang, and scoped static refusals/Simd authority.
2. Run one AOT unit, simd::tests::static_lane_permutation_uses_baseline_packed_shuffle_and_exact_immediates. Check the real by-value CLIF: same SSA packed source, two explicit little-endian views, exact four groups of mask bytes in out-lane order and returned packed vector; nominal compiler zero return must be independently unreachable. Recompile those same real function bodies for baseline x64 without CPU feature discovery and verify their register-form PSHUFD immediate bytes. Also emit and parse a real AMD64 object with the two original native function symbols; no linked Wang process is needed in this unit.
3. Use one frozen default Windows CLI for five healthy jobs: source VM, package, truly source-free cold ABI 2, default build-bin --no-plugins, and execution of that new AMD64 PE. Check one original module, links empty, required Simd only. Capture true BeforeExecution, exit, both raw EOFs and eventual natural Active=0.
4. Validate this dedicated change strictly, without reporting a canonical check not run here.

## Independent gold

The integer fixture exercises different lane positions, a negative lane and a repeated selector, then confirms its original vector is unchanged. The floating fixture seeds an independent raw-byte window with negative zero, a negative signaling NaN payload, the least positive subnormal and infinity. Both the repeated-selection and reverse-order results are observed by an existing byte store, not Math.Float32ToBits; surrounding bytes are unchanged. The final 1234 proves four once-only eager vector evaluations. Expected stdout **17 LF lines, 111 bytes** with SHA-256 844128B4E022549BDF0B8570CDD8AE3B9055D7BD8606F55ACF4736F991AFE63A.

```text
32
10
43
-21
-21
-21
43
10
4286653253
2139095040
2147483648
4286653253
2139095040
1
4286653253
2147483648
1234
```

Source and plan only. No compiler, application, CLI or strict validation has run. No full P0, dynamic shuffle, cross-platform, hosted, global effect or end-to-end performance claim.
