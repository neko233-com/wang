## Source gate

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-resumed-drain/verify-source.ps1`. The script verifies the original full scope digest and rebuilds only its drain projection. It does not execute Wang.

## Focused checks

Use the isolated compiler and `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_scope unit_capacity` for the nested proof and prior observer controls. Test real permits and cold reproof separately. Reject stale sites, altered announcements, wrong wait storage, missing TLS, duplicate delivery and detached calls. Keep the older compiler and default dialect as negative controls.

Use `crates/wang-core/tests/support/typed_unit_scope_drain.wang.txt` on source VM, source-absent cold and default Win64 PE. Require success, empty stderr and exactly the last two original scope lines, each newline terminated:

```text
main-return before scope
scope drained nested frame
```

Bound every process and wait for cleanup. Do not count a full scope migration from this isolated projection.

## Integrated Foshan C2b drain receipt

- Exact tested code b7870369bbc149926f6c0e35f2f43ce31919395d; Win64 runtime COFF SHA-256 D18C7462CA372A6A3B71F87A86737E20D071F45A55F3F6F3862F04E52768C213; opt-in CLI D264D5C212956BAA9904AF1C18EF8C3DA3B3697EA43E10E57F9FDCF3E1D76E68 and flag-off CLI DE16233C860DFB9962B327FDF278D3A819B0B0C2B3CBB641C212000D71224032.
- 40 enabled focused Rust checks (4 child + 20 source + 10 archive + 2 corrupted proof + 3 scoped VM + 1 Win64 lowering). A separate C probe checked 10 scheduling/admission fault modes with owned process reaping. Root gate-close failure in that C probe was simulated; the joint compiler verifies the real root path in code, and this exact actual PE receipt is the healthy source control only, not a forced TLS failure of the compiled PE.
- The single frozen drain subsection passed source VM, a new cold archive with no loose source and real self-linked Win64 PE. Output in order: main-return before scope, then scope drained nested frame. Old C2 exercise_scope and B3 sequence_limit passed actual VM/PE controls. No newly residual Wang processes.
- The same-source disabled CLI passed 20 source + 10 cold focused checks and the original full legacy scope in VM and PE. ABI2 refused the real experimental archive before parsing; the old C2 ABI3 reader refused during independent source reproof, before installation. No cold archive format, main, default, other platforms or production claims changed.
- C2b covers only the drain subsection. Multi-observer failure aggregate and ancestor-cycle distinction remain open, so the full original scope file remains unmigrated.
