# Shared acyclic scalar CFG: focused Windows evidence

Foshan, Windows x64, 2026-12-15. This is a native consumer of the existing checked scalar graph, not a new VM or a bytecode format.

## Checked graph and actual CLIF

Source `d98d184a08c831aaa1d41a0acebd5234297f1b92`, tree `78e394478ed0bd83ba6c28249600777a247563c1`. One offline, locked `-j2` run of `wang-core` and `wang-aot` lib tests filtered by `native_scalar_cfg_`: 3/3. A separately checked function with identical spelling and source cannot borrow another body's graph. The AOT tests use the ordinary `compile_function_body` entry, verify instruction counts against the checked graph, and inspect actual CLIF. Only the true successor of the original Bool argument reaches `sdiv`; `srem` and the unsigned comparison are also emitted. A call body and a loop body have VM graphs but use ordinary native lowering. The cast has no verified scalar graph and also stays on that path. No zero divisor or rejected Wang program was executed.

The pre-enrolled Cargo Job (PID 78664, no other heavy root) exited 0 after 162,845 ms, with both EOFs and Active0. Its fresh test binaries and dependency files were traced to Cargo's actual compiler-artifact records.

## Healthy application evidence

Source `dd9ab5c51c3ecba12595aedafb73c23c7d5a69c5`, tree `47fba27a94b486774d28b1bfd0933fbeede17f82` includes the tested CFG implementation and fixture byte for byte. One pre-existing shared Cargo invocation produced the frozen CLI. Its raw compiler-artifact JSON identifies new CLI, Core and AOT units, not Rust test variants. Each dependency file was matched to its real unit and normalized source paths under the checked build root. The CLI unit, published binary and frozen copy have the same SHA-256. No new aggregate `wang.d` was emitted or used.

Source, a fresh one-module ABI 2 archive run from an otherwise empty folder with new user/app-data/temp roots, and a default self-linked AMD64 PE32+ built without plugins all produced exactly `-128\n0\n0\n1\n5\n3\n1\n` (17 bytes). Both loose source and manifest were renamed before the cold gate. The archive's source bytes match the original; the native image ran alone in its own directory. Only the cold run wrote stderr: `[wanglib] installed shared-native-scalar-cfg v0.1.0 (1 module(s), entry src/main.wang)` and LF.

All five finite Jobs had before-execution enrollment, exit 0, both EOFs and natural Active0. Packaging, cold execution and the PE had Active1 at root exit, then reached Active0 before cleanup. No process was forcibly stopped. The fixture uses divisor 2 and checks short circuit, guard selection, int8 wrap, unsigned uint64 high-bit ordering and healthy call, loop and conversion fallback. Output parity complements, but does not substitute for, the CLIF route check.

| Item | SHA-256 |
| --- | --- |
| Focused AOT test exe | `BC4F2AE1F64025CEAD8D1CBC8C8C55A19D4CEC3AE9FE5D349F41F6EFB29C21EC` |
| Focused AOT test .d | `F722BBFF6CF53A16AEF84AE8ED9CB585D99AEF399A2063C77BF21629079E3BE4` |
| Focused Core test exe | `B308582D9EFAAAC73BB86C190360EF1689F68270B0EF0DCFF79A9E8EB809EFF0` |
| Focused Core test .d | `8B1543BEA7DB60EA1FBA36515FD8841C69A75CDF33A255919AF3EBCF555C1215` |
| Shared CLI | `1CA12B11B49A6FE3B3638B974903206A3A4A38A5AC86D25A8CB6F4EFD5167E32` |
| Real CLI unit .d | `ECDD751832559668AED6CA2158DFC885F947381E5E0481387BDE357CD694B2A2` |
| Real Core unit .d | `7E577FB480DD6C8D87485A63453EFB37C755E887672C80C324B1F5713A2D196B` |
| Real AOT unit .d | `76B283A5B2921F0766E9BB122911FE64B515F27EDBCFCCBA3425AEADFBCCD6A1` |
| Healthy archived fixture | `7BF5C6E7164B630327BBF14A7CD34A7AE8FE931B78342205E353B7FEA424C5B9` |
| Staged manifest | `7DC66526A477A59DF95B24395D9BBDCF0C531C8C72B3DFF075651913F0D0DB3F` |
| ABI 2 archive | `59AF957EA2EB18547F08E24D79A4AC613185F21F2B48D7721C959CA197132F81` |
| Cold source-absence record | `A99E7D35F1ABDB395F3CC01958F7B6836DCAEE35B6A02DDDDD8199EBDFBDD835` |
| Default native PE | `90865BC3F5062F0542EF5F7AB0112C67B95C81873783461BCDCE7E83E3F1CB2C` |
| wang.pack.json | `F782AE90A37D544F9762B80A1F096F4F76F9383BB1A5A1021A8F035A41CB0D82` |
| Each healthy program stdout | `A609FA23125EBBDF47DE3292F608898CFD31E4DECC598067B25B62AB428F6A65` |
| Cold stderr | `F4DED58BDA6E4725980C7A8337FDD6710D4D1E0A87A768341D06F17D6278E993` |
| Consumer script | `FB54B58EEF4D87FD37CA979D243064B7E45A9B7EA18EE009675905FF1572BA3C` |

| Evidence bank | Receipt SHA-256 | Artifacts JSON SHA-256 |
| --- | --- | --- |
| native-scalar-cfg-d98d184a | `651EF513CA944999F49B17594427BF27BC4FB6D17F36888D4C32CC364022463F` | `BE95A4D946FB35CA98B43A736972C1A0E326FBCAFACE270CFFA08FC5B14D2AB0` |
| shared-next-dd9ab5c51c (unit-only proof) | `D29328E7BC8FDAF159BF8B510929058E4AE8E2D6F7209E5160239B5AB24A6EB8` | `C3087563AA2EABF4AC6133E55932B111A94DC416A742D29515AA5CF69DA24EFE` |
| native-cfg-consumer-dd9ab5c51c | `8CF4F150B4A7B980EE3BDFA4B2E9395C81ABE63FE6193C7A56A42BFCD235F506` | `5D2BA1E05C8FCCC90C09CB0C3C06EAC4C5DFF394D458F0717ED96C82E8123B08` |

This covers only the verified call-free, acyclic Bool/integer graph in Windows x64 self-linking with plugins off. The VM, archive and runtime ABI are unchanged. General conversions, calls, backedges, ownership, cleanup and other platforms are outside this shared graph scope.

## Specification checks

The first scoped strict attempt on the original 565-character normative paragraph exited 1 due to the over-500-character warning. The canonical strict command did not start. Original Job SHA-256: 1CD6ADA5D5D31481C2350BABB41AAB45D8619530900C454F93C294649A98FC40. Original stderr SHA-256: 016D1728C1D79BA041FAD1A03B04AA8CE76794ECB09C3632D7B916C1CE67F9D6. Both streams drained and the Job reached Active0.

The same rule was shortened to 437 characters in the delta and canonical specification. Scenario obligations are unchanged. Both scoped OpenSpec strict commands then exited 0 with both EOFs and natural Active0. The independent documentation tree's validated canonical SHA-256 is A7D364CF2E514D1DDAA8F8E4C980008A16492EED48CF6B4FEA21F14D5DDA2C63; delta SHA-256 is D34CD1BCE23B0635EA60F21D4B73272091A41799771EF57C99A0D2CF40CB65E2. Strict receipt native-cfg-spec-dd9ab5c51c-format: BEAC5CF47CA497D78A2D55BC84EE468FFE65D6A2244E4275C219E9BB96FE03FB.
