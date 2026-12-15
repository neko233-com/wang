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

## W74 integrated verification

The same frozen CLI from `d1164ebd48b5b38e19f674fafec2b9930482caca`
passed five healthy steps plus the dedicated strict check. Source VM,
the actual source-free ABI 2 archive and a freshly self-linked AMD64
PE each emitted the identical 434 bytes (two LF lines), SHA-256
`2E99EF1C871A6C8454B29F7FD34367526C2CDFB78D3A20CD79ADC03A3D79D46B`.
The same-column optimization is compared to independent arithmetic
and actual distinct-column and sentinel readbacks. The original
10,000-frame example was not rerun and no timing win is claimed.

The genuine archive SHA-256
`6F409F65F0CB48F6BD2720A68F1EE6DE99727EF05B1CC3BD647516C8803EBBCA`
contains the exact three original sources and the two package links
`main -> soa -> binary`, requiring `soa,binary,Simd`. Cold stderr was its
normal install notice only. New AMD64 COFF SHA-256
`314B27211A3F6B0B3DBE5FB5AF8E0F55A79E18E0BD91C9D20AD779D538A87986`
and actual plugin-free PE32+
`BA1D5AF9663EBE8D032E19AD9229AFB47E0BC96E0746EEE256F5CE095CB9EF0D`
were verified. All six Jobs reached natural zero with genuine rc0
and both EOFs. Consumer receipt
`87FE19B7885E0ABBE87AFA316AB8079F717738ECCBE739318C80D6E268484351`;
dedicated validation index
`B9D0D59BCD8603D99603D574C7D8E5A3A3D515265D66316C4F3CD0F36CA8D79B`.
