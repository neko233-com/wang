# Same-slot uint64 literal inference: Windows x64 evidence

## Checked specialization

The focused core run used `143b58c4a6ca4b8f92382c2da279a73ed1ff7ceb`, tree `bf2c6abfcf9e50de9f7bc31b31accdf4849daa3d`. One offline, locked Cargo invocation ran the three integration images in [tasks](tasks.md), with `--message-format=json-render-diagnostics` added for artifact identity. **22/22** passed, none skipped or filtered. These results belong to that source, not to a second test run on the later integration.

| Target | Passed | Executable SHA-256 | Depfile SHA-256 |
| --- | ---: | --- | --- |
| specialized_wide_literals | 3 | `CE689C1F7D49A081E6752E7EA2D75514AEABBA1F084DFE08F57CEA1C99939D8E` | `27940A6C6E286A0474B0C0913DEF1E3C7E2475732A5212391515E58D09CD9EAF` |
| specialized_generics | 17 | `7E82942841A36F0BF115D27E4C93C18FF1B76EB0081B0EC56806F236F2B5250B` | `3569702193A40A31DC0A12DD131D137385E6F2744AF1993F32B1276D938E4222` |
| checked_wide_integer_literals | 2 | `6C7311FE53F18B091402A7375C52A59A5C1871B42CD68F71AD8DD9F51A333C42` | `165ED0A45607A06FB61F6E63AEA65545AF8DCCE377ECADB27A446EFD5768AACD` |

The new group checked high-bit and all-ones unsigned constants, both argument orders, separate same-name declarations in two modules, reversed type tuples in declaration order and reuse within one tuple. Nine invalid contexts retained `E_INT_LITERAL_RANGE` on the exact magnitude; a conflicting concrete argument retained `E_GENERIC_INFERENCE` on that operand. An assignment result, an unrelated parameter, a previous call and a nested expression do not provide an anchor.

## Integrated program

The default compiler came from `e7b1a1f74540ca7be79325d62106523add2a768c`, tree `c8381f348cc16f3dd03b02befa72b71d99673126`. All eight files of the change and both imported modules matched the core source revision. All four runtime objects matched the bytes in the same frozen CLI. The six ordered Types inputs produced marker `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`. No separate compiler or runtime rebuild was needed for these consumers.

The [fixture](../../../tests/b04-specialized-wide-literals.test.wang) passed strict VM testing **1/1**, one thread, with no skip. The formatter checked that file without changes. In a fresh directory, the identical entry renamed to `main.wang` plus `fixtures/b04-generics/{left,right}.wang` produced a WANGLIB v1, ABI 2 package. Its three sources were byte-checked; both imports are relative, with zero package links. The cold directory contained only the package, using a fresh Wang home. The sole cold stderr line was `[wanglib] installed main v0.1.0 (3 module(s), entry main.wang)`.

Source VM, isolated archive and standalone self-linked AMD64 PE (`bin-aot`, no plugins) all exited 0 with exactly **27 bytes**, `1234\n0\n9223372036854775809\n`. The trace checks that the four nonliteral argument calls run once in order. The other lines check uint64 wraparound and a result above int64 max. Only `openspec validate infer-wide-integer-slots --strict` was run for the specification, and it passed.

| Artifact | SHA-256 |
| --- | --- |
| Entry fixture | `6939786AEE9E34F14601B6300C9ECEB0D8550423A7BCC7115420BE4B20D638CD` |
| Shared build manifest | `E4777AF72DAB89BF117EAAA97586B61C6D388E0E8D1B87EBDA93DD1900A7DD8B` |
| CLI | `AF47A61A490E84FEF04C4E9B62CEE20C6A41FD3D40D36E2719E6DFDEB95DC673` |
| CLI depfile | `4F2092000C78CA14A7EA4914157578C54164A2E60D350E89976CAD3DCDA066A9` |
| Archive | `E7534BA64418B5EFFCEB678183F78603A1A604D58F0368C5CEBB9772405C7960` |
| Native manifest | `7DD0B3B34072F3E20C73BD8E8DD14C6AAA91CB6C49D87B3F68104C346FCA09E5` |
| Native image | `9C37BFA5C655CA146D1FBBF18D32C8F280B40FD045126B5E2ED94BFB25082A63` |
| Each of three stdout captures | `719C8F7C1579595D9DD4BF42D342AD576CE6BF29610C69CAB37F3A9ED1EAB22C` |
| Core receipt index | `2A80D38B8FA42B513D58AAEF6B47E774C1C4BBDDF2DFD8BCC32BE6C8EDFF0825` |
| Eight-consumer receipt index | `90C4FD9AABA59583491B9219D0680DE5312207AE47D8163EC4DDFC218DB421DA` |

All nine bounded Jobs were enrolled before execution; stdout and stderr reached EOF, with exit 0 and natural final activity 0. The PE Job briefly reported one active process at root exit and drained without intervention. This closes the scoped literal context only, not arbitrary generic bodies, generic classes or other platforms.
