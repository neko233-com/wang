# Windows x64 verification: directory inventory

## Measured source

Physical Windows x64, normal user, offline. Measured the composed files at `483666f5169ceb74e08c999b0b6ed05e0ddbf465`, tree `e124c723fef0800b5df6715001b0f232fe5e8c9d`, including the [UTF-8 root change](../require-utf8-win64-fs-paths/verification.md). The earlier narrow-root implementation was not run. [The original gate](validation.md) is retained unedited (SHA-256 `26D2AE032DD3A1D701B9B969AA4F3FFDEFF71C2F3CCDED547AF5BF105644AA78`). Hashes below are SHA-256.

| Input or artifact | Digest |
| --- | --- |
| runtime_types.c, physical bytes | `4F343D95F95781F43F0C80D097BBFAD11F8BD26D079082CF7FAD06AA8282DC38` |
| Six-file marker after `wang_types_input_v1_` | `e7622bd4659682df74d090511cc697e331730e10d0f3eb80ec609e2f0fdddc9f` |
| Private Types COFF | `D36619111F5A91893025BFA585EC3F0A4CBFE74F3964E3A4187E8ED50CE6ECFE` |
| Unchanged FS / sync / log COFF | `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183` / `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` / `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| Shared default CLI / dependency file | `60A5E9A5CBA5ADE72FDA17864F09ABE6FECF693A0833591D4E48D857A8E9A047` / `C6D62A261EE8DE5066F47B144935210F9BF2A6350D5F4F2EEA99807D9E7A0E4E` |
| [Three-test input](../../../tests/fs_walk_inventory.test.wang) | `CB7AA3CBE408FA4FCDD9ADBD6DC0DE2A71CB3975EDCAB0618D72E07455D3A957` |
| [Consumer](../../../tests/fixtures/fs-walk-inventory.wang) | `6753000A9CF5AD19A9EFB187E91EC1A3043819580F9B5A438B9466995976C547` |
| ABI 2, main + fs, 13,043 bytes | `19C627B6BC6404F763B7D384865B48B824DF9198F85ED67CE46EDC6D3B545B92` |
| PE32+ AMD64, 55,808 bytes / pack manifest | `A5D8839AE091EE6B829BB8F0A98B56F9772DACCE109C7D5828DA29AA62472FA9` / `1B695A8D96E889A8F777F860B70A43CF0F5B9EC8E917875D728A4FABD2D19484` |

Only Types was regenerated, once. The shared default CLI was built once by the combined language gate. The filesystem gate checked the exact dependency paths, embedded objects, marker and both Wang modules, and did not invoke Cargo. No sandbox override, plugin, external package or cached developer build was used.

## First results

- VM: 3 passed, 0 skipped, 0 failed. Strict native: 3 passed, 0 failed, 0 unsupported. Checked component ordering, independent live results, an empty directory, a missing one with its original path and a leaf under 26 directories.
- Source VM, isolated ABI 2 without the source file and the actual self-linked image each emitted the same 47 LF-terminated names (1,101 bytes, `7B97DEE9688D3E2F690BA31F83EFAA0858DBFFD7BF5B706A6A51B8419E01D57D`). The independent literal inventory included a directory preceding a same-prefix file, decomposed and precomposed names and a supplementary character. The host checked ordinal names, file/directory identity and file bytes before and after each run. The PE import descriptor's on-disk FirstThunk (RVA 74856) named the same 43 imports as the lookup table (RVA 74504), including FindFirstFileW, FindNextFileW and FindClose.
- The [unchanged report](../../../scripts/wang-source-report.script.wang) ran once in script mode: `modules=3 scripts=1 tests=2` plus LF (28 bytes, `25922A3669534B03459B39625A110F88A59B267483E7F9008C79EECBAAEE0965`). The test, inventory consumer and path consumer each passed a separate read-only format check.

## Receipt boundary shared with the path group

Processes started in owned Jobs before execution. Types exit 0 with both output streams at EOF; only a confirmed Job member (compiler helper vctip) remained after grace and was stopped in that Job. Final active count zero. Types receipt index `AB06047FA2ADC801AA50DFFE5EDAE24F95FF6AA38235822BF7F3FFE66E8607CE`. The separate filesystem gate used a fresh WANG_HOME per image and 20 s deadlines (30 s for tests and linking); runner `8726F0EABDD4E1B7CD3DB3E7FA957093B31EFF69786FC125AA4D246798E611EC`.

The first 17 filesystem Jobs all exited 0. Job 18, strict validation of this change, exited 1 because R18 exceeded the requirement-body length guideline (stderr `0DE89557D9AC33D13082ABEB8E4262724D8637B06E7D5CA0D4D4CE9C5D8BF50D`). The gate stopped. No application, fixture, format or compiler command was repeated. The original 129 top-level evidence files hash to `C85027D9E4E2E1FA84FCD849BD28402C6B7BC21EA93C6BA324B96970F2FFAD15` (ordinal names; uppercase file digest, two spaces, filename; UTF-8 lines joined by LF, no trailing LF).

At docs-only `3c5794e08c53f5420364e9525ce3adb430ccc299`, the two deltas and current spec retain the limits and refusals, now with explicit scenarios. Only three strict checks ran: this change, the path change and stdlib-fs. All three exited 0 with valid results (receipt index `701CAB5928FF2648AD5439385B03128B1679EFA7D6947F0A57E96FF7989D907F`). OpenSpec additionally noted that the R18 addition already exists in the current spec; no archive operation was performed. All 18 initial Jobs and three specification Jobs reached both EOFs and zero active members naturally, including the initial nonzero exit.

Not measured: reparse or permission cases, races, injected OS or allocation failures, the maximum list budget, deletion, other platforms or a full suite.
