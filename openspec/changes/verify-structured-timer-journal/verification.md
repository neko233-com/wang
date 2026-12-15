# Fixed-clock room journal: scoped Windows x64 result

## What ran

The [fixture](../../../tests/fixtures/room-event-journal.wang) was measured at `0b36c4a616933244d1d0f50483e380dba2fc8e7c` (tree `d39922fbd28a77b6ea8d5103093d6d7ade8b6d37`, parent `531df9d10bd3ed8063e6d4cf6b54cd35830780c5`). The [original input and oracle](validation.md) are unchanged (SHA-256 `0A85115EC64B87DD30DFCC401254E3AD93DDC7A077313A0E0826E6E9CB6CC530`). The initial run passed; no retry or CLI rebuild.

The frozen default compiler came from `e7b1a1f74540ca7be79325d62106523add2a768c` (tree `c8381f348cc16f3dd03b02befa72b71d99673126`). This was not a fresh build of the fixture checkout. The two trees agreed on timer, heap, core logging, builtins, checker entry, AOT logging, log runtime, runtime types and CLI entrypoint. The measured depfile identified those producer paths. The comparison did not assert whole-tree equality or exercise the independent reflection changes. All four original AMD64 runtime objects and the source marker for Types (`859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`) were found in the CLI.

| Input or product | Bytes | SHA-256 |
|---|---:|---|
| Fixture copied to main.wang | 2,617 | `F2925145E5EA9CB8F11BFBF574A81703EC463411BA644C615E4375192CCF899D` |
| Embedded timer.wang | 4,409 | `D12593133457C781C1091C46ECFC7F6791DBB60A9666A12725714B9B7765887F` |
| Embedded heap.wang | 4,410 | `0C94E28D730F192519FF5E2682268FB505814E6870200C0C430604EEB0D8A077` |
| Embedded log object | 52,457 | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| Frozen wang.exe | 33,117,184 | `AF47A61A490E84FEF04C4E9B62CEE20C6A41FD3D40D36E2719E6DFDEB95DC673` |
| Frozen wang.d | 21,128 | `4F2092000C78CA14A7EA4914157578C54164A2E60D350E89976CAD3DCDA066A9` |
| Compiler artifacts.json | 1,339 | `E4777AF72DAB89BF117EAAA97586B61C6D388E0E8D1B87EBDA93DD1900A7DD8B` |
| app.wanglib | 12,371 | `C06F6789F76D41A01EDEE33D702DE709A764C1CBAF8A3E0C6B57163A743B54B6` |
| Self-linked main.exe | 50,688 | `E345A515BDEF9B2B1EB0893B3E0F612AF803AA8F84A3F5447E750AB4EDF71979` |
| wang.pack.json | 2,770 | `C4A6B446F8FEEA6FF888E3EE271BB2E8904C6A5C8F27DABBC290E3C829C52DB4` |

## Observations

- The source VM, cold ABI 2 replay and directly invoked PE32+ AMD64 image ran in separate, initially empty working directories with fresh Wang homes. The archive contained all three exact sources and exactly two edges, main → timer → heap. The private source copy had been moved out of scope; only the archive was present in the cold input directory. The self-link manifest reported `bin-aot` and PE retention.
- Each route checked the argument trace (23 for InfoFields, 123 for Event, including suppressed DEBUG) and the queue budget assertions. Save preceded timeout at 36 ms, then save preceded report at 45 ms; closed fired at 46 ms. The next phase remained 55 ms.
- All five [predeclared sink digests](validation.md) matched **and** exact raw bytes matched. Each directory contained only the specified .2, .1 and current log files (247, 459 and 230 bytes). Concatenating them in that order yielded 936 bytes, SHA-256 `D5E11C914CE2D509B38D12660EB38FD23F38BBF80F4BCBAADB768FBF63676CBE`. stdout was 580 bytes; application stderr was 356 bytes. Cold stderr preserved a 63-byte installation notice (SHA-256 `C5499E6C289BCD3B666D1B21E451B5FA5AB4383E925917593118299F84F0BCD5`) before those exact application bytes. Full cold stderr: 419 bytes, SHA-256 `F6291416964A91C0DA785A22384D025A54203BCC09B5B939EFFBA22A306C1589`.
- The format check reported one file and zero changes. Both scoped strict checks (`verify-structured-timer-journal` and `logging`) passed at the measured source, before this documentation-only receipt.

## Supervision and boundary

Eight Windows Jobs: source VM, archive build, self-link, cold run, direct PE, format and two strict checks. Each root entered its private Job before execution, returned 0 and reached EOF on both raw pipes. All eight had zero active members at exit and on reap, with no forced cleanup. The private helper changed only stderr capture to a byte stream. No characters were trimmed or normalized.

- Raw-pipe helper SHA-256: `F3F080339F96B379333F54314C2332E142090B4C9523EDAE0B1B0445F56D8C3F`
- Harness SHA-256: `BE984C2ABEFFD9D36E179AA0A24275D571C1B1A4B311A52B0077D306CEB0433A`
- Local 89-file evidence index SHA-256: `0B62064C49330324A3CE9AC3E4B7B97DF575A3826677BEE99A1D13A804BF260E`
- Result summary SHA-256: `D7EF2AF9F8C5C83536D7AE5B55831DD30712F8E2E2CA5E227C936C6209654845`

This establishes only the specified single-owner, injected-clock workload. The two pipes were compared separately, not merged to infer ordering. It does not establish wall-clock order, concurrent logging behavior, absence of internal rendering work, retention past two rotations, I/O failure handling, non-ASCII Windows paths, or any other platform.
