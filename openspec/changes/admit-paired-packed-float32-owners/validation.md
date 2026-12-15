# Validation: paired packed float32 owners

This is a plan, not a verification receipt. Use one focused Core filter group for the three `packed_pair_` tests plus existing binding and rejection controls: `cargo test --locked --offline -j2 -p wang-core --lib -- packed_pair_ packed_float32_only_admits_the_exact_owner_and_local_aliases packed_float32_owner_is_not_a_general_list_or_erasable_value --test-threads=1`. Check both backing identities and release with VM-private weak references; compiler refusals only use checked source and do not execute it. No intentional low-memory run.

Use one shared measured Windows CLI and `tests/fixtures/packed-float32-paired-frame.wang`: format, actual source VM, create an ABI 2 executable archive, consume it without loose Wang source and with a fresh home, self-link a real Win64 PE and execute the PE without CLI or a plugin. Confirm original archive source, both `Bytes` and `List` required, no links, and exact empty diagnostic streams except the known cold installation message. Verify the same 120 ASCII bytes, 15 LF-terminated decimal rows, in all three outcomes. Independent expected SHA-256: `1975A90D39274FEB58A439C385E9E9C6BFEB81170BD39AB848189518AE89AC4D`. Independent reference: update [10,20] twice by [1,-2], keeping 100 and 200 as sentinels; add the scratch scalar 1 to the second coordinate; grow [1,-2] to [1,-2,-4] while the position range is still live, then set velocity ordinal 1 to 12−17. Convert scalar values to IEEE binary32 unsigned bytes, not via Wang.

```text
2
1094713344
1098907648
1099431936
4
4
3
4
1120403456
1094713344
1099431936
1128792064
1065353216
3231711232
3229614080
```

For `tests/fixtures/packed-float32-paired-allocation.wang` only: format, self-link and run its quiet Win64 PE with the existing process-local `WANG_AOT_MEMSTATS` measurement. The two capacity-8 owners each allocate a 24-byte descriptor and a 37-byte request (36 payload bytes including length + one trailer). Under the existing small-bucket rounded allocation and 24-byte allocator block header these are counted as 56 + 88 bytes each. Grow one to capacity 16 under the other's read loan: one 69-byte request counted as 152 bytes before releasing the old backing. Expected in this fresh empty process: 5 allocs, 440 allocated bytes, peak 440, 5 frees/440 freed bytes, 0 current, no stdout. The measured boundary is existing instrumented small blocks, not OS RSS, broad heap/GC behavior, failure injection or a zero-allocation contract.

Validate `admit-paired-packed-float32-owners` and canonical `foundation` individually with OpenSpec strict. If the combined milestone also changes foundation, run that canonical strict just once on the assembled exact source. No full, non-Windows, native optimizer performance, generic List, async, ABI, or invalid-runtime validation.

## Observed Core slice only: Foshan Windows x64

Production source stayed at `47bcba263240badfbbde6eec86e345bf67c46df8` (tree `fdcae17aa31ca7fefb26c66f5f544551cfb6c9ed`, parent `8b7e1be21c218f3d6a8b79c0b5ed78fc7477a338`). The one locked offline `wang-core --lib` command above, with `--message-format=json-render-diagnostics` for real Cargo artifact identity, ran five tests: three `packed_pair_` cases and two directly affected original packed binding and rejection cases. All five passed, 171 filtered out. The real VM storage unit confirmed two simultaneous distinct byte backings, growth of one without changing the other, stable logical owner identity, and both weak references expired after frame release. Checker/IR units confirmed distinct allocation slots, ordinary alias binding identity, two lexical loans on separate owners, and at-check rejection of a third owner and same-owner conflicting use. None of the rejected snippets were executed. The normal frame sample was checked but not run by these Rust tests.

The job was enrolled before execution (PID 62492), held a separate target and temporary home, recorded no other heavy root immediately before launch, and ended in 59004 ms with exit 0, both raw output streams at EOF, zero active members and a reaped root without stopping any child.

| Observed artifact | SHA-256 |
| --- | --- |
| Actual Cargo unit AMD64 PE `wang_core-2f0902cb067af24b.exe` | `7A9EB15E21B6294463B46AE6636DFA06D0D9EF32834286AFC78E7CE560194B10` |
| Actual Cargo unit dependency file `wang_core-2f0902cb067af24b.d` | `E8B841E17516B77B57893E9E90B8EB6808DA1B723A2E3263B0881DDAA84336F2` |
| `test.out` / `test.err` | `2F432F56074C435E0C97D822D7056BAA51F9A574EA267BCE8770E3D3B8B1AB73` / `D97FA683799AE23E6FCFDD477CAE774CF49F4819180EC66300C7DE596F2ABA09` |
| `artifacts.json` / 12-entry `receipts.txt` | `02339EE0395876CE3E0FFBEAA919E74644C582109EC7072BB0728D4B69903868` / `A23910D3A6CA5030A9CB7C5DAFD33C1222941078C0399631C37AE0E75FC0072E` |

The production CLI, Wang source VM, source-free ABI 2, Win64 self-link, independent PE run and native allocator counters remain unverified at this point. Nothing here establishes generic ownership, default List storage, async loans, OOM behavior, arbitrary native heap accounting, or cross-platform behavior.

## Observed paired consumers: Foshan Windows x64

The combined source was `af424038e6ff1bead72aae86dd0700e74402ddf2` (tree `7563371d51518d7f4d367aee1400989f4609eb24`, public base `8b7e1be21c218f3d6a8b79c0b5ed78fc7477a338`). Original fixture bytes and the checked packed source were preserved. One shared locked/offline Cargo CLI and host build produced the actual default `wang.exe`, SHA-256 `DBCB35E250B98DAEE30E38927F4DF13A1B22038A10CB9C387F4C0416832A8C82`; build receipt `DB33B84937C59545454F554A1B49DACD0B956926B14B28FB9C279FC156E1C9C7`. PID 93120 was enrolled before execution and exited 0 with both streams at EOF, a reaped root and no active members without stopping a child. The host DLL was not used or executed in this verification.

Both format checks, the source VM, ABI 2 pack, self-link, source-free cold load and true independent Win64 PE behaved as expected. The three application stdout files matched all 15 LF-terminated rows (120 bytes, `1975A90D39274FEB58A439C385E9E9C6BFEB81170BD39AB848189518AE89AC4D`). The single-entry ABI 2 archive carried the exact fixture, `Bytes` and `List`, and zero links; the isolated cold directory contained only the archive and used a fresh home. The fixture crosses loop break/continue, proves that two windows can coexist on distinct owners and swap roles, and grows the velocity backing while the position window remains exclusively borrowed. Final coordinate sentinels, both lengths and capacities, and the independent callee scalar agree across all three routes.

| Measured consumer artifact | SHA-256 |
| --- | --- |
| Source-free ABI 2 archive | `C486006C88B19F83B2A8398318916A230003BBCFFA11CF25B3B06513AEC3CCD8` |
| Functional standalone AMD64 PE / pack manifest | `3F9B68421CB77CD0AB55028353AA558395A5D19CA3B0EBFE65CED0977A47EBA5` / `EBCEBDEB556EA9AA81354CEDED6222BF77E7A46C87F60176B08469F16D66C722` |
| Quiet standalone AMD64 PE / pack manifest | `DA0FECA4D7217CD7C12304FCFDC28B14B1DB3591B11832667EC1BFCFAC5D3D02` / `29F154A8223CBB4600012E4B09F7170C527A6D29F84BAB87D58487C8B2C927DA` |
| Frozen 70-file initial proof | `A641FC4946AA877FC4B7B8B209E25C41323FB21FCBD4FF3AAD848FD6170229B6` |
| Corrected measurement/strict receipt index | `F04CD3FB01EB1B1632BDA9C21A5300A60B5118ACB5DCEB193CA878489869CB6F` |

The initial wrapper ran nine bounded Jobs, all true exit 0 with both streams at EOF and natural Active=0. Its quiet PE ran successfully but the wrapper supplied the wrong environment variable, so both original streams contained zero bytes and the wrapper stopped before the dedicated strict command. A preparatory continuation then failed on PowerShell's read-only HOME variable before starting either Job. Neither first attempt was erased or counted as a successful allocation measurement. No application, archive, link or format from the initial eight successful scopes was repeated.

The corrected continuation used the existing byte-for-byte frozen quiet PE, set `WANG_AOT_MEMSTATS=1` only on the enrolled child, and performed the single previously unstarted dedicated strict. PID 63692 had zero stdout and the exact 91-byte stderr line `wang-memstats alloc_n=5 alloc_bytes=440 free_n=5 free_bytes=440 cur_bytes=0 peak_bytes=440` plus LF. PID 38264 reported `Change 'admit-paired-packed-float32-owners' is valid`. Both Jobs exited 0 with paired EOF, natural Active=0 and a reaped root; no compiler build, self-link, unmeasured application retry or shared canonical strict occurred in this continuation. The stderr hashes are `B42305CB7E00C103F2E8F5C4D5259DD9DA690142F2C00B70C74730A85504C31D` for allocation and SHA-256 of the empty byte sequence for strict; strict stdout SHA-256 is `FBBA4E9BFFCAC2095B7EEC7DD96B62C81574C64C74CCE9F14FEF63D34055BEC9`.

This is evidence for two simultaneously live small packed backings, one growth, and balanced runtime allocation accounting in this specific quiet PE. It is not a promise about all allocator buckets, OS retention, OOM, ordinary List, multi-owner extensions beyond two, public ABI, asynchronous borrowing, or other platforms.
