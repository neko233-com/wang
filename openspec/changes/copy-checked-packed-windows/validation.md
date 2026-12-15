# Windows validation plan (not executed)

Use only one targeted Core group: `cargo test --locked --offline -j2 -p wang-core --lib -- packed_window_copy_ --test-threads=1`. The three new units check all small range combinations plus near the existing numeric limit, the exact two checked births and operand identity/order, and static rejection of missing/dynamic/expired or wrong-mode sources, owner conflicts, suspended parent and async. Do not execute rejected input.

On one shared Windows CLI: a fixture format check if part of the approved group, source VM, pack, real ABI 2 archive execution with no loose source, true Win64 self-link and independent PE execution, and one dedicated strict check. One bounded native Job may contain the self-link and a direct PE child with separately captured true exits and both EOF. No old-group replay or new standalone compiler build. The archive has one unchanged module, zero links and exactly Bytes/List.

Fixture `tests/fixtures/packed-float32-cross-window-copy.wang`, SHA-256 `69851D03D3FF6B9E5FDD9AF5EE40701C3EB7AF2EECF29ED80385BD970A74CA2F`:
- Initial source rows [900,1,-0,smallest subnormal,canonical NaN,8,901], readable window rows [1,6). Destination parent begins at row 1; its independent nested write child is rows [2,7).
- Successful relative offsets 1→1 and count 3 write destination rows [3,6), preserving the exact three bit patterns and both canary families. Then two benign small relative misses inside the physical owners refuse independently (one bad destination, one bad source), a valid empty end-pair succeeds, and an empty range beyond the destination window fails. Report outer/inner sentinels and the complete source and destination rows after these attempts, following the existing list lengths and capacities. Trace values 11,12,13 cover argument order and exactly once.
- Independently use binary32 bit words and ordinary array slice arithmetic, not Wang, for these 27 LF-terminated lines / 201 bytes: `40017843624C4E04039B534845CC1BF0D8B0098219586AD4F916B3097C7972F1`.

```text
5
5
1092616192
1116471296
1147207680
1065353216
2147483648
1
2143289344
1090519040
1147224064
1120403456
1092616192
1101004800
2147483648
1
2143289344
1114636288
1116471296
1128792064
7
7
9
9
11
12
13
```

Do not infer allocator-wide effects, checked handling of arbitrary unauthenticated pointers, same-owner overlapping copies, async or other platforms from this group.

## Measured Windows Core group (partial; no Wang application execution)

The single offline Windows x64 Cargo group above ran against source
`141b1d0dadd0f7f36c956c71f94d40e925abfbb6` (tree
`76372bb13891bd9ab02e3e8215f649ba30f76769`): **3 passed**, 191 filtered
out. The exact test selection checked bounded byte-range arithmetic,
the two checked owner births and ordered scalar operands, and rejected
unproved uses at checker time only. It did not execute any rejected
program or the healthy Wang fixture as a standalone application.

The Windows Job admitted Cargo before execution (PID 55388); authentic
root exit was 0 after 54.969 s. Both stdout and stderr reached EOF.
Active processes were 0 at root exit and cleanup; no process stop was
requested. The receipt bank is `packed-window-copy-core-141b1d0d`.

| Receipt or artifact | SHA-256 |
| --- | --- |
| `receipts.txt` (11 indexed files) | `B935E4901D6E4B2C27361D9C1A0EE4CEB96755EB1D05E15D94B68D4E810042F8` |
| `artifacts.json` | `553DD3A037DFF67BE6DC1F522EFEE34A03F1683A1304F308564FF26798E2B596` |
| Actual Cargo stdout, `test.out` | `ABE5FA37380E48A1DB68650DFF701DFDF6C7889A322C41720C0E789C2228E56E` |
| Actual Cargo stderr, `test.err` | `495779EDD155F42607FEDA348C3E4604A9A5F45AC5B7F1ED6623CAD95DB528BC` |
| Job result, `test.result` | `20BB86551BCF89707B068461FDE950884E77AC523DA54FEFC4854963C07F9958` |
| Job exit and cleanup, `test.cleanup` | `F4DD03FDBBD9C7DD67FE97C929D91C67B93D126CC0C453DB7C85FE1B76B60F92` |
| Actual AMD64 unit, `wang_core-2f0902cb067af24b.exe` | `118979D1A0F8672CBDCC222A906ABF0F560AA4912A50465FBEF707D9E299C7BC` |
| Cargo's matching unit dep-info, `wang_core-2f0902cb067af24b.d` | `3098C5BA087B4C1EF2662A0695E35AC640E46B605F2FD925A1E4EF261AC0C139` |

The remaining source VM, source-free ABI 2 and self-linked Win64
consumer routes, plus the dedicated strict spec gate, still await the
single shared CLI. This unit result is not a Windows native behavioral
or whole container/view contract closure.


## Measured Windows consumer group

The healthy application checks reused the one frozen Windows CLI from
`f2378869e656d5541093773aacf7d1b333ac3302` (tree
`dac6a12c73ae92079403b12e6136bd2a36ba3433`). Before launch, the four
packed product sources, the fixture, and the dedicated spec matched the
pinned implementation byte for byte. The CLI and aggregate
dependency data were checked against the same producer, with matching
Core, AOT and CLI unit dependencies. No additional compiler build or
canonical spec validation was run by this group.

The first wrapper stopped before admitting any Job because its
hand-counted line label was 26. The independently computed reference
was always **27 LF / 201 bytes**, with the same SHA-256 below. A
separate wrapper corrected the count and counted raw LF bytes; the
fixture, reference bytes, CLI, and Job commands were unchanged. The
original diagnostic was not a Wang or OpenSpec result.

The first actual run passed all **5** bounded top-level Jobs: source
VM, archive build, source-absent cold ABI 2, native self-link and direct
PE, and `copy-checked-packed-windows --strict`. The cold work directory
held only the archive; its one fixture module had zero links and exact
required capabilities `Bytes` and `List`. The native job captured the
true self-link (PID 83872) and AMD64 PE execution (PID 126764) separately
with exit 0 and both EOF; the PE ran in an independent directory.
All five top-level processes were admitted before execution and reached
exit 0, both EOF and natural Active 0 without a stop. Byte-identical
source, cold, and native output was compared to the independent
reference, including the three raw float32 words, canaries, independent
relative misses, exact-end empty copy, and single scalar evaluation order.

| Artifact or receipt | SHA-256 |
| --- | --- |
| Frozen CLI | `0B8A7FC7140D954864DB2A635591FE353A446B73D279E6D7969296733E7353BC` |
| Producer `receipt.json` | `90FF1D6B073FBCEDA02EFDC48532C94EE246DA1C2BE2BF65C8284EAAC3B896B6` |
| Genuine aggregate `wang.d` | `BA5B939BDF43C0029D1528467596239D74798B3AD5D5F2EF5432D5B8AB9CC44C` |
| First preflight `identity.txt`, no Job | `9B0212AFD4F6E476E0E713ED6003EC01B09F7965FF3555D866425EEB16F38159` |
| Actual consumer wrapper | `D9E47EB086D717D5BDF8EE3A759B189052F05B83F6B5613FCAE09A60B47200FD` |
| Contained native driver | `AE0EAFFA24665DE5251C37707ADB8B442A293B6FD3DC79742F582133A26B38EC` |
| Actual `functional.json` | `6B8CF5D49C0C8FD9635ACFB18B4DB4190D2C83A089B71484F1B24F6D80925DEA` |
| Actual `receipts.txt` | `4DD0BC669A732109BA1714B4710CE647D332E9FB6DE452E7CECFBDC256C20050` |
| All three stdout streams and independent reference | `40017843624C4E04039B534845CC1BF0D8B0098219586AD4F916B3097C7972F1` |
| Actual cold ABI 2 archive | `BA5C73A94D5C221E1F950C36D7F201DD6FB02B2CFA0747ED8D1B58DD5A0B2D29` |
| Actual standalone Win64 PE | `762073A9268B2C91D8115CD539703D6B005BD0BE916B3823AA5E8316F54D811A` |
| Native `wang.pack.json` | `D22E5C144668367DF356CE9808C76BE6922D8DDFACA39B4B39ADAE6760CC1D25` |
| Dedicated strict stdout | `0606E702A302AA4477A0DC331CADEE4E0CFF3E5A309B396E9B4EFEEC524B4D5E` |

The measured scope is the admitted two-owner synchronous binary32
operation and this exact Windows fixture. It does not certify a generic
container, arbitrary or aliased byte views, external ABI or async,
allocation counts, or other targets. Unsupported uses were not run.
