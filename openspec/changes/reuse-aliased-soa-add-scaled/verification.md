## Planned scope only

- Review the three source hunks around try_add_scaled: one exact column-identity guard after unchanged preflight, one conditional second vector load, one conditional second scalar read. Preserve the original destination-first read, Add/Mul expression and scalar normalization/storage. The independent healthy oracle checks semantics, not native instruction counts.
- Use one same-source frozen CLI embedding the measured soa.wang (and unchanged binary.wang) for tests/soa-add-scaled-alias.test.wang. Run source VM, build-lib, run the archive in a fresh source-free directory, default Win64 self-link without plugins, and direct execution of the new AMD64 PE. Check three exact original modules (entry, soa, binary), checked links from entry to soa and soa to binary, and exact capabilities soa, binary, Simd. No C asset rebuild or external linker. Every process must be bounded and owned before execution, exit naturally with both raw EOFs and leave Active=0.
- Dedicated strict change only; canonical validation belongs to release coordination. Keep examples/particle_replay.wang and old generated sample outputs unchanged. This is not a replay of the 10,000-frame example or the whole SoA suite.

## Independent expected bytes

The seed is a 9-by-3 little-endian int32 backing buffer. The only legal target window is column 0, rows 1..7 inclusive: one complete packed group and a 3-row scalar suffix. Independent integer expectation for alias with scale -2: 111,-2147483647,-2147483648,123456789,0,-1,1,-1073741825,-222 in column 0; then distinct column 1 with scale 2147483647: 111,-6,0,123456790,-2147483637,2147483614,-2147483570,-1295964047,-222. Compute each result in wide signed arithmetic and reduce modulo 2^32, then use four little-endian bytes per word. This includes both row sentinels and byte-for-byte preservation of the neighbor columns. A separate wrapper observes the same buffer. Invalid window/index/shape return false and legal end-of-column zero count returns true without changing the snapshot.

Exact stdout is two lowercase hex lines with LF, 434 bytes, SHA-256 2E99EF1C871A6C8454B29F7FD34367526C2CDFB78D3A20CD79ADC03A3D79D46B.

```text
6f000000010000800000008015cd5b0700000000ffffffff01000000ffffffbf22ffffffb3feffff0700000000000080ffffff7ff5ffffff21000000b3ffffff8ed73e0dbc0100005b0000005c0000005d0000005e0000005f00000060000000610000006200000063000000
6f000000faffffff0000000016cd5b070b000080deffff7f4e0000807128c1b222ffffffb3feffff0700000000000080ffffff7ff5ffffff21000000b3ffffff8ed73e0dbc0100005b0000005c0000005d0000005e0000005f00000060000000610000006200000063000000
```

Source only; no measured allocation, timing, compiler behavior, Hosted, cross-platform or full P0 claim.
