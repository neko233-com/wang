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
