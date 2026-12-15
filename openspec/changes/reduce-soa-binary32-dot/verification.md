# Windows x64: ordered binary32 dot products

Measured the integrated source `e58ed177748dc04bd1baeba47355d0a6fe0b25d2`, tree `2ea4f8a3a1c3be392b782c21841b0c858bd5b672`. Its eleven files for this change matched `8d409e30ba7a4074ec697e914b79edb69935c497`. This receipt was written after the run. [Original plan and independent expected words](validation.md), SHA-256 `1486847DFD35A1254AAACB3EB87727AA7BF17A89DC2DF84F95BFDDB87987BD11`.

## Inputs

One frozen default CLI served all routes. No second compiler or runtime-object build was performed for this group. The shared build manifest bound the executable to the integrated source and dependency file. The CLI contained the four expected Windows runtime objects byte-for-byte, including the Types marker `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7` recomputed from six raw inputs. The three embedded Wang packages also matched their files byte-for-byte.

| Input | SHA-256 |
| --- | --- |
| CLI | `497951043846471DBD64155191798AB6B72027169FBEC926D9AEBCCF0D428A72` |
| CLI depfile | `5A6BA117FDC97CA23154EAE98BCE672DECEDB4C51153B87CE810291D2CBCEEB1` |
| Producer manifest | `A7FCB348978280CD35F5C3E86DE1D9034879E69517F68F90D310C8873F515151` |
| [soa_float](../../../crates/wang-core/stdlib/soa_float.wang) | `6F4B07539D8178E1319EF327341B468A114A978316329E96FD9CBF12B287E397` |
| soa | `25E91EA9724A0733016C6BF52009A0D2D045D93A7E40077DB8076B0375F50272` |
| binary | `95E51460B8E2AF036618CB29F3922ADB351DEA8F93AC4EB1E48EC4543A7C48DF` |
| [Numeric-column suite](../../../crates/wang-core/stdlib/tests/soa_float.test.wang) | `394B7F46E873117BEB79F6DE555A9F5C5ACDD0E9203FC3A9405FDDEFE6737882` |
| [Fixture](../../../tests/fixtures/soa-binary32-dot.wang) | `1D2114E890C2544FBBCDB6F392A60B7EDFA8E40EF61C2F93160F06883A659273` |

## Observations

- Strict VM: 4 passed, 0 skipped, 0 failed. Strict native: 4 passed, 0 failed, 0 unsupported. Each selected only the numeric-column test file. Its three existing cases remained and the new overlapping-window case produced 70 (0x428c0000) with every backing byte intact.
- The source VM, isolated cold archive and directly launched self-linked PE each matched the oracle independently: **25 LF-terminated lines, 155 bytes**, exit 0. The first eight products summed to 5, not 6 as with two independent subtotals. Adding the tail yielded 10. The separate-rounding examples in both paths yielded +0, doubling the minimum positive subnormal yielded word 2, and both observed NaNs produced 0x7fc00000 without changing the input payload. The last seven results were 0, -1, -2, -3, -2, -3, -2 in the fixture's output encoding.
- The ABI 2 archive had exactly four sources, each matched byte-for-byte. Its four checked edges were main → soa, main → soa_float, soa_float → soa and soa → binary. The loose entry copy was moved out before cold execution. The isolated archive directory contained only the archive; the only cold stderr was the four-module install notice. Source and PE stderr were empty.
- One read-only format invocation on the three exact copies reported 3 checked and 0 formatted; all input hashes stayed unchanged. Strict OpenSpec validation passed for `reduce-soa-binary32-dot` and `soa`.

| Output | SHA-256 |
| --- | --- |
| Each stdout and independent oracle | `3D0FAADEBAC6B8328BB26DF71EBB0F252E93E1831C32252333CEC0A9510DB897` |
| ABI 2 archive, 31,578 bytes | `11DBA5149B476BA3019348CED878270C07CB2F798A4E835B8D4BE83D9606A0A1` |
| AMD64 PE32+, 20,480 bytes | `1780B889294ABB804E2B7E360F4900A1E6F729226E6010D3903CBA6C367E9A96` |
| Native pack manifest | `DECEF14C04334A2D3A2AC0379692F372E0A2892008487E065C961C766149E290` |
| Four archive edges | `37D7363463EB4359F1C488B5CB386F29E6E336D51450BA74FCC1A924636BF3BE` |
| Gate script | `5E2238A9C686AEFC55606705CEBF94F0496B2E1D0A47868DCE0FA489713F4503` |
| Local 80-entry receipt index | `7BF05F49870E13FCB4357F8E6175ED5548810EC5BB7FE2C960A6A4E134B800B1` |

Ten private Windows Jobs enrolled before execution, with separate working inputs and fresh Wang homes. Each exited 0, both output streams reached EOF and each Job reached zero active processes naturally. The PE Job briefly reported one member at process exit and settled to zero before cleanup. No forced stops or reruns.

This is evidence for one reduction and these inputs, not a performance promise, an underflow-to-zero check, coverage of forged storage, concurrent mutation, whole-program determinism, or another platform.
