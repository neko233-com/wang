## Planned focused gate

- `cargo test --locked --offline -j2 -p wang-core --test simd_float32_tail_windows`: exactly three pure checked-source tests, including verified int32 operand order/arity, policy and statically rejected shapes. No rejected Wang program is executed.
- `cargo test --locked --offline -j2 -p wang-aot --lib simd::tests::float32_tail_accesses_are_bounded_before_any_payload_load_or_store -- --exact --test-threads=1`: one scoped object-only test on Windows x64 MSVC. Inspect production CLIF for logical length/header offsets, guarded dispatch, zero without a payload-pointer read and a common non-writing rejection edge. The real positive branches have accesses of 4, 8, 8+4 and packed 16 bytes with little-endian unaligned flags. It then builds an AMD64 COFF from the same checked native functions; no generated program is linked or launched in this unit.
- One immutable default CLI for five healthy steps: source run of exact `tests/simd-float32-tail-windows.test.wang`, build-lib, isolated no-loose-source ABI 2 run, build-bin --no-plugins, and directly executing the actual AMD64 PE. Inspect one archived module with byte-identical main.wang, no package links, `required=["Simd"]` and the empty default module policy. Source, cold, and actual PE must have the same raw gold. Only the cold banner is expected on stderr. Record actual BeforeExecution, exit status and both EOFs, and wait for natural owned Job drain. No old tests, C/runtime assets, rejected program execution, or other platform.
- Validate the dedicated `check-simd-float32-tail-windows` change strictly and coordinate the affected canonical specification once. There is no P0 row closure from this scope alone.

## Independent output and canaries

Each group prints the requested count, then four raw binary32 words with LF separators. For counts 0 through 4 the known prefix is minus zero, least positive subnormal, signaling NaN word 0x7f812345, then negative infinity. Every omitted word is zero. The source reader's exact-fit logical window starts at unaligned byte 1; stores start at unaligned byte 3 both in an exact-fit buffer and in a larger buffer with a sentinel suffix. The fixture verifies seven eager argument observations, value-copy independence, all untouched leading and trailing bytes, empty-at-end and empty-buffer operations, plus the signed-zero/doubled-subnormal bits of a finite vector add. The output is **25 LF lines, 113 bytes**, SHA-256 `50B74ED391A81D9A756A282436C86DF06DAF82B05ED740A1F6CE03B0D7826948`.

```text
0
0
0
0
0
1
2147483648
0
0
0
2
2147483648
1
0
0
3
2147483648
1
2139169605
0
4
2147483648
1
2139169605
4286578688
```

## Actual scoped compiler evidence (Foshan, Windows x64 MSVC)

| Source | Scoped result | Guarded process | Raw evidence (SHA-256) |
| --- | --- | --- | --- |
| aabc1267440b024946d30e431a2297ee61dc9af7 | First core run: 1 passed, 2 failed. The checked IR resolved the exact typed eager operands and distinguished the partial operations from full windows. The first failing observer expected the source alias "bytes" rather than the actual "byte[]" diagnostic type; the second expected a body-level NoAlloc diagnostic rather than the existing byte[] formal-type exclusion. | PID 32420, cargo exit 101, 19,077 ms | Job 2D262A7757033173D2EBFA36CC7221BBE24201650C6F2CC4A1E74C16D407508E; frozen failed artifact index 2BD696303C7B28E8287DC6C76FB5D2A74FF4B18E9540FB1138ABB7D0D301A664 |
| bb0b8f1f877ace2604e88f264d45c347028e7683 | Test-only correction. The two fixed cases passed after skipping the earlier green case by exact name. Static refusals require the expected diagnostic codes and types where applicable, including E_SIMD_TAIL_TYPE for any and E_EFFECT_UNPROVEN for the existing NoAlloc formal-type boundary. | PID 39804, cargo exit 0, 3,025 ms | Job 4C869BE0962476572F144B0BB0EE7F1764AB23AAA380E5444D8DA091250FAD40; frozen artifact index EC911F9278EE469D2DB4F97BFAF9B85DC3EA0D9F0609E23A01468119A364F774 |
| bb0b8f1f877ace2604e88f264d45c347028e7683 | The single named AOT case passed with the original product source unchanged. | PID 35152, cargo exit 0, 25,075 ms | Job 3DC78083996F3324C9AF5155A9A724DED7B4529A07BC1C154D6F4041D71242D5; frozen artifact index A10F95D530BF9383341D8A537F289E6B84116BDF0E99E4C507913FB2B3E4ED4F |

The runs were sequential, locked, offline, and limited to two compiler jobs under each 180-second deadline. Each Cargo process was enrolled before execution, both raw streams reached EOF, and its own Job reached zero active members naturally without forced cleanup. The test-only correction did not change checker, VM, AOT, healthy fixture, or specification. No rejected Wang program ran.

The actual AOT unit checked live CLIF for both generated functions: logical length, not capacity, controls admission; a zero count reaches a block that does not inspect the payload pointer; the range and pointer checks precede every payload access; the common invalid edge contains no payload access; and the four positive branches have exactly 4, 8, 8+4 and 16 bytes of unaligned little-endian access. The unit emitted an in-memory x86-64 object defining both checked functions without linking or executing a Wang application. This is not evidence of finished CLI, ABI 2, PE, or strict validation, exact native instruction selection, generalized SIMD tails, or P0 closure.

## Actual shared CLI, healthy consumers and dedicated strict gate

The first shared CLI build at 98c39a5d73448d0cd8eb6d1807964f757f61bb5e stopped before producing a runnable CLI. PID 126548 returned 101 after Rust reported a non-exhaustive Fma32 arm in the combined root-eligibility checker; both output streams reached EOF and its Job was naturally empty. The original Job record is 6CA6AC9608928AAAD8C955A3F1ACCDD26931199212316BBB97CD9DDD11F9A6BE and stderr is BA2DCE2221735368ECD589E971BF87E489EBE9220AAE4432F57E8710F6482658 (SHA-256). Its direct child caa630a612b2f1f39346c2347ef5202bf5afcff9 (tree e19d9b1ecd5aeaaa3dfaaeb475ef90baace189ce) added only Fma32 to that checker's existing opaque-decline arm. It did not change the SIMD tail implementation, test, fixture or dedicated specification. No consumer ran against the failed build.

The corrected aggregate produced the single frozen default CLI (PID 61904, exit 0, both EOFs, natural Active=0). The verified CLI SHA-256 is 16D072F6FE782C0AE43DA86A72AF0C63887034896079C9A15B1A1986E222D1ED; its aggregate dependency file is 9010608A1945BD3615F1477D770A00D43C34DDF3454F98819F4AA982EEA957FF; producer receipt D8F23BE61D8BA0B061DCC6D8D59424AAD5B3A811B3B58B2BA8E15E43255F9724 also binds the real unit dependencies.

| Actual job | PID | Measured output or artifact |
| --- | ---: | --- |
| Source VM | 131488 | 113-byte gold, empty stderr |
| build-lib | 67720 | 3,299-byte ABI 2 archive, empty stderr |
| Cold source-free ABI 2 VM | 69392 | 113-byte gold; only the standard 63-byte install banner on stderr |
| build-bin --no-plugins | 113380 | Real AMD64 COFF and self-linked Win64 PE32+, empty stderr |
| Direct execution of that linked PE | 14864 | 113-byte gold, empty stderr |
| Dedicated change --strict | 68568 | Change valid, empty stderr |

All six authentic Jobs enrolled before execution, exited 0 with both EOFs, and reached natural Active=0 without forced cleanup. Cold, PE and strict briefly reported an active member at EOF and subsequently drained naturally. The three consumer stdout streams were identical to the independent 25-line LF oracle above. No negative runtime case ran.

The cold archive initially had no neighboring source and contained one byte-identical main.wang, an empty default module policy, no links and exactly the serialized capability ["Simd"]. Ordinary Bytes.New and indexing are not serialized as typed byte-window authority. Archive SHA-256 89A388D4604331A7E83B6E045F2F67F505CE622FB969671292E3AB44CE65F7B6; original image SHA-256 52100E6289961B87FD62237CF0BA338833734FE2619B1C9D92F0B8EED1839937 (17,408 bytes); associated COFF 0B292F2C1A75C3537D17516DF40CFAB6C269F4AFB369881DC16EDFDB4F36B5B7 (8,445 bytes). The PE imported only kernel32.dll and had no delay imports. Consumer receipt 9B37BCB2759E608B10D73805A79383E001D3916D827D63BC8D87B141CC1C3475 and dedicated strict index 8E6F4BDE43659DF496C2CF5285B5ECF4A985A1BDA12AF4B85F1DB8A954B67F88 bind the raw outputs.

This evidence covers the two binary32 prefix intrinsics and the verified default Win64 route only. It adds no evidence for exact instruction encoding, other CPU/OS configurations, hosted native mode, concurrent mutation, invalid dynamic ranges in running programs, broad SIMD tails or P0 closure. Canonical specification validation was outside this gate.
