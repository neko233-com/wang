## Source checks

Run `pwsh -NoProfile -File ./openspec/changes/check-bounded-unit-range/verify-source.ps1`. This confirms both original controls, the three projection replacements and one direct launch per conversion. With the isolated compiler enabled use `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_range_`. With the compile-time flag unset the positive source cases must be refused.

Both programs use 3 PCs with selectors 0,1,2; edges 0x602; masks (incoming, new, exit) of (0,15,15), (15,0,14), (14,0,14); no ordinary writeback. The backedge preserves 15. The original retained and guarded targets are 0x870024 and 0x470024. Repeat lengths 1,3 and 8 remain checked under symbol renaming. Only the guarded program has a Break at zero-based ordinal 3 inside the range. The top-level range ordinals are respectively 5 and 4.

## Controlled execution

Use bounded, owned invocations with cleanup and wait on all paths. Compare source VM, source-absent cold package and self-linked Win64 PE separately.

- Counted: `enter counted range`, 0 through 7, 41, `enter counted range`, 0 through 2, `counted graph clean`. One stderr line: `wang: task panic: counted iteration fault`.
- Guarded: 0/100/1/101/2/902; 0/100/1/101/2/102/3/103/908; 0/906; 0/100/1; `guarded break clean`. One stderr line: `wang: task panic: break guard fault`. The cancelled step returns false; that is a legitimate early guard, not cancellation of the observer.

On faults the final target must remain independently gated and both the frame and iteration-local owner must drain. Use a private scheduler harness, not timing delays, to test cancellation, over-budget delivery and the boundary between completed effects and rearm.

## Combined Foshan evidence

Exact tested source 08ed2ef912abce16851a9866aeeb5345e951db65, rebuilt private COFF 2AEEBDFE94A613860832F74A6E6568C8B112B25C6EC12D1D83F667D02FF5D5C9 and enabled CLI CCC514D43188EE65CAEE0D4E94106163069E32A54BF98CD8633490DE657A84EA. Six checker cases, private VM repeat group (14 scenarios) and one guarded Win64 lowering case passed. The independent private MSVC C group covered 15 normal/cancellation/error schedules and 15 malformed registrations, including wrong counter and remaining budget and refused stale guard forms. Actual counted_loop and guarded_break matched original output, ordered errors, owner semantics and final target independence on source VM, cold with no loose source, self-linked Win64 PE. Packages A1825BE9312A0326661FA3C0F13B831129E238E47EC36B83BD28B8486D3C6222 counted, 05B031971B67F4F8DC403A70FA9F21405A9CACD56787FFD89843C92BAE836186 guarded. Earlier D4 ABI3 refused new plan during reproof before install; public W23 ABI2 refused header. No owned child remained. Explicitly not same-source disabled rebuild, mutable phi, unrestricted loop, old generic raw Join or default activation evidence.
