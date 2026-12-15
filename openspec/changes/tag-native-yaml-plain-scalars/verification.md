# Plain YAML scalars: Windows x64 evidence

The measured integrated source was `d611098e933fd52bc4e4defd6f61c0a0ad6e791c`, tree `75134dfbdb3c9c7720328d0a126c03074af26c9a`, on public base `f22137ab5852255c43cb04ab78180e8bfee22f85`. All eleven change files matched the isolated source `52a90740d24f86339721158bbe20236106fbdb23`. The [original plan and oracle](validation.md) remain unchanged (SHA-256 `52CA3F0B60474D68D40DE886709CC2A43DC9957A8A85CDB152943BE73CADA01E`).

## Artifact chain

- Rebuilt only Types once on the isolated source. PID 15068 returned 0 with both EOFs, no stderr and the expected AMD64 COFF. The outer supervisor **returned 1**: at 119742 ms the sole remaining member was its own compiler helper, vctip PID 109080 (start ticks 639329024892085255). The finally block stopped only this Job and confirmed zero active members. This was **not** a natural drain. The object was independently checked and sealed without recompiling.
- On the integrated source the six relative names and raw input bytes matched. The Types object was copied from that receipt; verified Sync and Log were copied only into absent ignored paths. FS remained tracked and unchanged. All four AMD64 objects were found byte-for-byte in the new CLI. Its dependency file covered the candidate and all six sources. The new marker was present and the old one absent.
- The first draft command for writing the build harness had a PowerShell quoting error before staging or launching anything. The corrected script parsed cleanly. The single locked offline default CLI build used two Cargo jobs with debug info disabled. PID 115856 exited 0 in 27079 ms, both streams closed and zero active members without forced cleanup. There were nine wang-aot and three wang-core warnings. No consumer used an earlier CLI.

| Input or build receipt | SHA-256 |
|---|---|
| runtime_types.c | `EC79ED4D8C54538B90CC3C5F132C956F6F9A92B6A10C7A273EBCED10B5FBE94C` |
| json_parse.inc | `BDADFADE5CC143F5B2411805287A0D7AF909DE3CBFD421BFD15D08A31CBDD1CA` |
| Six-input marker digest | `f776151b8d120d7b9010cd288d1878ef53953a6e99dfd88ae8f92d699bbe76b4` |
| Six-file digest list, both checkouts | `AFE46D6D35DBF00A8871142EC2125DEF85C37EB9521EDDA60F94E647517AA225` |
| Types, 376638 bytes | `3CDD48F8ACD63DA8756F7FEB45ED8D27710C3924903511C06C1395F583ED6A26` |
| Types stdout | `DA3290B051B1F62732F5168494A51CA29DC446CA3CADD7B230E1E4E9F34E5402` |
| Types result | `8E6323F4EB7E02EDB17FB1C6A402D6DC0195ECA5274D4501451C17274D3B1828` |
| Types cleanup | `D228EAE626F8EF17D0E439F8546134D44D17E4E3C81D57E99CE5B2C343BA0153` |
| Types index, 13 entries | `7CC19C3C9864E81EBF88FD0D06E02B64FF3937B16F36806BECCBF178868D6A79` |
| Four-object digest manifest | `11DE2A50ADBB12E5B4DE4D1A82793CA500A190D7AF92E40FCDC285228AEACAA7` |
| CLI, 33021952 bytes | `035E7650342A250D8273E4E410814F798AE164F3260517843CB382B332666DC7` |
| CLI dependency file | `9EE8F035949D7B1EC8A351CBF68BE4BDDBDA0B857D1702E255FC0C6A2B7AB176` |
| Build harness | `AA68700C2CDF88B8C655D3AECF7421BD5691ADE3174B9678B94AB81C6002631D` |
| Build index, 15 entries | `DF0D76C66FE3862158D084CF4D1830C78B6196C92452E676D2F5035247B8AB06` |

## Consumer gate: 10 of 10

The initial static preflight counted both the selector's declaration and its invocation in the file's ordinary main. It stopped **before any consumer Job**. Only that check changed: require a unique matching function declaration immediately after `@test`. The product, original test, fixture and expected output stayed fixed.

- Only [scalar_tags_do_not_coerce](../../../tests/json_scalar_kinds.test.wang) ran with `wang test json_scalar_kinds.test.wang scalar_tags_do_not_coerce --strict --jobs 1 --verbose`, then with `--native --native-timeout-ms 15000`. Source VM (98628) and strict native (97920) each reported exactly 1 passed, no failures, skips or unsupported results. This directly checks JSON integer, decimal, exponent, negative zero and null remain distinct. The file's main and its other tests were not run.
- [Healthy mapping](../../../tests/fixtures/yaml-plain-scalars.wang): source VM (67136), archive build (109176), default self-link without plugins (67628), cold VM (131336) and direct AMD64 PE32+ (123768). ABI 2 contained one exact source module. The scratch source moved aside before cold execution in a separate directory containing only that archive. The 63-byte install notice was the only extra stderr.
- All three outputs matched the independent **29 lines, 624 bytes**: six booleans, twelve signed numbers including zero, inline/wide transitions and signed 64-bit endpoints, and eleven strings including padded identifiers, near matches, quoted values and escaped NUL between Unicode characters. Fixture format (66908), strict change (29780) and strict stdlib-serialization spec (93360) passed.
- Each of the ten Jobs was enrolled before execution with a private home and a 20–30 second limit. All ten had both EOFs and exit 0, with zero active members at exit and no forced cleanup.

| Consumer artifact | SHA-256 |
|---|---|
| Initial preflight script | `726CF6E99EE3C82274BD8700D614F15CEBD90C99EE98A3AC255BCF70D641CB04` |
| Initial preflight log | `14499F972F124A2FA4D3F45917FEC2C9FF9B42100AD7D1F449D04608638BF89E` |
| Executed selector-safe script | `D0A4B1C665438A03A6397A1F12B759DD7F4F6CA5F11E2DA6D3F47ABFBEA9B7DE` |
| Fixture | `E8BA15708937F6B9BE3C20A25DB6FEBE34BCCB57ECC5009015E8087682874497` |
| Expected and all three stdout streams | `2478AA8B834D35B14DE462F528BFEC3CC13EA02539298303364C1F3237FFF1C5` |
| Archive and cold copy, 2664 bytes | `ABD5915EB64EFF793948926BCBC55FC1F71B245C213A9B15AEAFD84D4E1BBEE7` |
| Native image, 32768 bytes | `3FF565B16D677CA078435BF605B5D3A5F0DFBF29E53D93FFF6F2E7287C678F74` |
| bin-aot manifest | `DE20E06A6C088444084CF1352FC679B3BCF1E20E9195B1796AC6C1F99F388D57` |
| Consumer summary | `D9D28C625EF2B98ADF3907807ADD4C15065F9F9511A7AC8EEE15920D40887D98` |
| Consumer index, 75 entries | `80192FB7BF52BBA0FCC7888B5B33E427167CACBADF21476A4A3AAA2F509B95F1` |

This checks healthy flat scalar representation only. Larger positive integers may be representable by the VM but exceed the native signed range. Range refusal and allocation failure were reviewed in source only. No bad-input execution or OOM injection, general YAML/float/radix support, full string contract or additional platform is claimed. The existing quoted reader was not changed.
