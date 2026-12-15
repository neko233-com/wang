# Windows validation plan (not executed)

Use only one targeted Core group: `cargo test --locked --offline -j2 -p wang-core --lib -- packed_window_copy_ --test-threads=1`. The three new units check all small range combinations plus near the existing numeric limit, the exact two checked births and operand identity/order, and static rejection of missing/dynamic/expired or wrong-mode sources, owner conflicts, suspended parent and async. Do not execute rejected input.

On one shared Windows CLI: a fixture format check if part of the approved group, source VM, pack, real ABI 2 archive execution with no loose source, true Win64 self-link and independent PE execution, and one dedicated strict check. One bounded native Job may contain the self-link and a direct PE child with separately captured true exits and both EOF. No old-group replay or new standalone compiler build. The archive has one unchanged module, zero links and exactly Bytes/List.

Fixture `tests/fixtures/packed-float32-cross-window-copy.wang`, SHA-256 `69851D03D3FF6B9E5FDD9AF5EE40701C3EB7AF2EECF29ED80385BD970A74CA2F`:
- Initial source rows [900,1,-0,smallest subnormal,canonical NaN,8,901], readable window rows [1,6). Destination parent begins at row 1; its independent nested write child is rows [2,7).
- Successful relative offsets 1→1 and count 3 write destination rows [3,6), preserving the exact three bit patterns and both canary families. Then two benign small relative misses inside the physical owners refuse independently (one bad destination, one bad source), a valid empty end-pair succeeds, and an empty range beyond the destination window fails. Report outer/inner sentinels and the complete source and destination rows after these attempts, following the existing list lengths and capacities. Trace values 11,12,13 cover argument order and exactly once.
- Independently use binary32 bit words and ordinary array slice arithmetic, not Wang, for these 26 LF-terminated lines / 201 bytes: `40017843624C4E04039B534845CC1BF0D8B0098219586AD4F916B3097C7972F1`.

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
