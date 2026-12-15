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

## Actual scoped compiler evidence (Foshan, Windows x64 MSVC)

Both bounded runs used source a00290be9d0bd70438de8d8da8efd1bb9a577da4, tree 8f2bee67639b4ccad0807916b514050193dd8b30. Its sole change from 4a850ee256f479159aeece2367c6bb77c10278c4 is the stronger AOT assertion inside the test module. The product and the independent healthy Wang fixture are byte-identical to the source pin. The fixtures for static refusals were never executed. Both locked/offline jobs were sequential; each enrolled one owned member before execution, exited 0, reached EOF on both raw streams, and reached Active=0 naturally before cleanup. Neither used a forced stop or had a competing Cargo root at enrollment.

| First measured result | Job | Raw SHA-256 |
| --- | --- | --- |
| Core 3/3: exact typed selectors and eager value identity; all 256 selector tuples; static type, role and capability boundaries. | PID 64496, 20,410 ms | Receipt 2E16FCC8B875FD5659BE179454612B01252E9132FDA793B44A767BB23D052784; frozen artifacts index 45898CB03D478BFE830A95891F71D514C8E4E520D8BD2E68B0DF61B975B3B334 |
| AOT 1/1: real packed typed CLIF, baseline SSE2 emission for both checked vector carriers, and genuine AMD64 object symbols. | PID 115472, 26,174 ms | Receipt 7FB70DEBBA856FB127FBAD2C459A85F83264D95AF10DCA1C9EE86EA2E8009D63; frozen artifacts index 92200ABBC467EA10E94DEC52378E36775C5AD82F6E2FE79093967036571D4921 |

The AOT test checks each live by-value leaf and its returned SSA value, and independently checks the unreachable compiler return stub. It tags the actual already-verified CLIF shuffle and requires one bounded emitted range tied to that tag, not a global opcode substring match. The baseline compile has no host CPU feature discovery. The complete range must decode as one SSE2 register PSHUFD with the exact immediate (0x72 for int32x4, 0x4D for float32x4); no relocations are allowed in these leaves. The ordinary compiler path separately produced a genuine in-memory AMD64 object with both definitions. This does not assert a specific host-feature encoding in that object, a general disassembly proof, or end-to-end performance.

Healthy source VM, source-free ABI 2, real Windows PE and dedicated strict validation remain pending. No default CLI build, linked Wang executable, canonical validator, or prior tests ran in this stage. No dynamic shuffle, full P0, cross-platform, Hosted or global effect claim.

## W72 integrated verification

The shared default Windows x64 CLI from `1d6cef46390477976e74488efe716dc2f54c09f4`
passed five scope-specific product steps and the dedicated strict spec
check. Source VM, an ABI 2 archive in a genuinely source-free directory,
and a newly self-linked Win64 PE returned identical stdout (17 LF lines,
111 bytes, SHA-256 `844128B4E022549BDF0B8570CDD8AE3B9055D7BD8606F55ACF4736F991AFE63A`).
The archive requires only `Simd`, has one module and no archive links.
The actual AMD64 PE was built without plugins, listed only kernel32 and
no delayed imports, and ran without a host DLL or alternate linker.
All six Jobs returned zero, both streams reached EOF and the owned
processes stopped naturally. Only the cold route wrote its normal
one-module notice to stderr.

- Actual ABI 2 SHA-256: `BCC92E95977FD1A11E1BBD5F2816588ACBBBFD3ECB4A81040A73D4D15138474A`.
- Actual AMD64 COFF SHA-256: `6FFAE4DB138FCBF22D19A0BE1A7F421329310E137B573C4DC90BAE2F39530843`.
- Actual PE32+ SHA-256: `6EA9C6CD9D0D61250281CAA53C31D546080C493E8FB8206C4EE73AC4F041D7C4`.
- Consumer receipt SHA-256: `927D294F76CA27A3DA35634CD32C358D21B510E67E714F5B731B06B084A17739`.
- Dedicated strict index SHA-256: `17D81328903CF0E5A47AF577B2A371A2D663D1AFA43BF534F849699C7F572B94`.

Scope remains same-input packed lane reordering/repetition with literal
indices, not general shuffles or any other architecture.
