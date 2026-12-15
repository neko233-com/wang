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

## Actual scoped compiler evidence (Foshan, Windows x64 MSVC)

Measured source 2a4a54b98cb8f9822c854f04c3ad9ab6149f37a8, tree 5f0c7454fb86fc70958eb09f8fefee944a909a6c. Both locked/offline commands ran once, in sequence, in their own 180-second Jobs. Each enrolled one owned member before resume, returned actual exit code 0, reached EOF on both raw streams and naturally reached Active=0 before cleanup without forced stop. Core saw zero other Cargo roots at enrollment; the object test saw one independent Watch root.

| Measured first pass | Process | SHA-256 |
| --- | --- | --- |
| Core 3/3: all eight exact typed call targets with their eager operand order, all 96 static count-and-kind combinations, and static type, scope and capability refusals. | PID 39288, 18,522 ms | Job A967823D6BB48A7DE2671F9A6F9096C4D89EE0A030C3019EF7902F7F3EBE9EF8; artifacts 5348DB19549216F938E151AB467DA7F456A8891900D59DEE32E40BD21AB1994B |
| AOT 1/1: actual live I32X4 by-value CLIF and baseline packed logic/shift emission, plus eight definitions in the independently emitted ordinary AMD64 object. | PID 44020, 29,908 ms | Job 6854B16DFFAD02DFC2D149FA27B562DBCB4EBBD3CAA954B879C6E1FBC8E09F6D; artifacts 44A2206CBE0F4A0911D156AB774B989D23E22886B7BB594F7BB708CAEAC46BD6 |

The baseline compile used no host CPU feature discovery. The compiler's allocated MachInst output proved packed logic, including PAND, PANDN and POR for independent arbitrary-bit selection. Each actual shift was marked in the verified CLIF and its dedicated emitted byte range proved a full 66 0F 72 register instruction, ModRM /6, /2 or /4 and immediate 31. This is not byte-pattern scanning, a claim about exact encoding of all logic, spill behavior or performance.

No rejected Wang, healthy application, linker execution, old test replay or OpenSpec validator ran in this phase. The five healthy shared CLI steps and dedicated strict check are pending. No broad P0, dynamic shift, Hosted, other architecture or annotation support is implied.
