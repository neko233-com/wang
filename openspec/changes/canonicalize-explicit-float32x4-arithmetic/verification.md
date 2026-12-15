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

## Measured scoped compiler evidence (Foshan, Windows x64 MSVC)

| Exact source | Run | Raw evidence SHA-256 |
| --- | --- | --- |
| 52f8532fb30ab4dd7c824028d0a9bfd0fad8406b / 920cde4bc2fd4ec8683f0ec41a3d6b55d6b5a525 | Three core tests passed on the first run. PID 60856, exit 0, 20,215 ms. | Job 87B455B369E23B6763655A75E54A1AE8E11E00D0172A9CA9620759C630C7C3A7; frozen executable/dependencies 725B2985FEB0C66D28EDE2F614967D3A8DE23A86C4CBB7B1B6877957E90FF5D1 |
| Same source | First AOT run compiled and started the single Rust structural test but failed on its assumption that the raw CLIF layout contained only one return. PID 69128, exit 101, 26,061 ms. No emitted object from that test is claimed. | Job 34FB89EAEBB512AB5A2A65895F43F26C4C44C05A04D7CE2BA49117E2EEC996FD; preserved failed executable/dependencies and streams 4E249DF51FA2D6CB4F9319D0E8D172011EFC5318239058B98B9A63356C831157 |
| 67c4c138507a2769e6f9840d595e93874388f250 / 559a8f9404e66f5274af317aa01aacc93ef4cec7 | Direct test-only correction; the same single AOT case then passed. PID 38064, exit 0, 5,414 ms. Core was not replayed. | Job 611D97010F28B6E3909FF1BABCD741B9191AB24EC33E15EDFF53F636EABECAD2; frozen executable/dependencies D2FADEF1C2DCF74CCD07FC1DA05FAF2727CFA02B3645CABD2A43095C0C2887BD |

The three process trees ran sequentially, each locked and offline under a 180 s BeforeExecution Job, with no other observed Cargo roots at enrollment. All streams reached EOF and all Jobs reached Active=0 naturally, including the failed test. No rejected Wang program, native sample, default CLI or OpenSpec command ran.

The corrected observer matches the compiler-owned cancel block, proves it has no predecessor and is unreachable, and checks its entire f32 positive-zero constant, splat, and SSA-linked return. The one reachable result is checked separately. For both opt-in operations the live function CLIF carries packed F32X4 operands/result, integer signless comparison and the canonical-or-original bit selection; the multiply/add cascade keeps two distinct arithmetic instructions. The two ordinary arithmetic functions have zero canonicalization selects. None of the five kernels scalarizes or calls a helper. The successful unit also emitted and parsed a genuine x86-64 object with all five checked symbols. This is not an assertion of specific machine instruction encodings or of the future application link/run.

## Measured healthy default Windows consumers and dedicated strict gate

The identical SIMD implementation, test and fixture were included in joint source f2378869e656d5541093773aacf7d1b333ac3302, tree dac6a12c73ae92079403b12e6136bd2a36ba3433. Its actual frozen default CLI SHA-256 is 0B8A7FC7140D954864DB2A635591FE353A446B73D279E6D7969296733E7353BC and the real aggregate dependency file is BA5B939BDF43C0029D1528467596239D74798B3AD5D5F2EF5432D5B8AB9CC44C. Producer PID 103148 exited 0 with both EOFs and natural Active=0; build Job C8B62680940CA637E02B141923131C4CD24F80CD259BA2E666D6469769511A8C and immutable producer receipt 90FF1D6B073FBCEDA02EFDC48532C94EE246DA1C2BE2BF65C8284EAAC3B896B6 record the actual dependencies. This slice consumed only the CLI, not the accompanying host DLL.

| Actual job | PID | Measured result |
| --- | ---: | --- |
| Source VM | 61108 | All 233 raw stdout bytes matched; empty stderr |
| build-lib | 38232 | 3,368-byte ABI 2 artifact; empty stderr |
| Isolated no-source cold ABI 2 VM | 131080 | Same 233 stdout bytes; only the normal 63-byte install banner on stderr |
| build-bin --no-plugins | 58352 | Genuine AMD64 object and self-linked PE32+; empty stderr |
| Direct execution of that linked PE | 38972 | Same 233 stdout bytes; empty stderr |
| Dedicated change --strict | 49408 | Change valid; empty stderr |

All six consumer Jobs enrolled BeforeExecution, exited 0 with both raw streams at EOF, and naturally reached Active=0 before cleanup. Archive creation, cold execution and direct PE execution briefly reported one active member at EOF before naturally draining; no forced stop occurred. All three actual execution streams matched the same independent raw 25-line oracle, including the preserved raw selection, separate multiply/add and four-digit eager trace. No rejected Wang program or repeat was run.

The ABI 2 archive initially had no adjacent loose source and carries one byte-identical main.wang, empty default policy, no links and exactly ["Simd"] as required capabilities. Its SHA-256 is 95BAADFA07B575215D848AEEA163ADAEFFB74D6F62B94AC1FC85B6B9DEF40E95. The real AMD64 COFF is 5,728 bytes, SHA-256 001D6ABA568CE77594458AFCCA36829A664E0D35552A4AFDC375702D2DE72F67. The directly executed PE is 14,848 bytes, SHA-256 E3B74C3AFFFD704FFAA6FA76635211D7A868E5AB5A6C81D519AE0C5F63BBCDEE, and imports only kernel32.dll with no delay imports. Consumer receipt 9E9EF1FA092A640BBBBE27528F09F634271A1CA85F77B95C00DA25C9B75F41A6 and dedicated strict index 15DA413368317F202A2CA0AF00CF1C1812DAE37E403B838F3ABBC9E5BC0F2819 bind the raw results.

No canonical specification validation, arbitrary floating-point environment, additional CPU or platform, Hosted AOT, @Deterministic admission, global reduction guarantee, exact instruction encoding or full P0 numbers/SIMD closure is claimed by these measurements.
