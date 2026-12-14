## Evidence available now

Run `pwsh -NoProfile -File ./openspec/changes/plan-unit-sequential-captures/verify-sources.ps1`. The audit checks normalized source hashes for all six original controls. For B1 it reconstructs the three migrated inputs from exactly two transformations: replace the explicit launcher with the named call; replace each Join/Await prefix with a captured wait and explicit terminal match. It compares the entire text to `crates/wang-core/tests/support/typed_unit_two_*.wang.txt`. It never builds or starts a worker.

Focused checks awaiting joint execution: `cargo test -j 2 -p wang-core --test checked_unit_await` and `cargo test -j 2 -p wang-core --lib unit_pair_rejects_corrupt_graph`. The latter mutates the registered graph itself, not only an external copy. The source tests include the full twelve spill slots and reject a thirteenth; this is not proof that a live Win64 handoff preserved every slot.

## Future behavior checks, not receipts

Use the matching controls in `crates/wang-cli/tests/resumable_task_parity.rs` and the two-worker gate logic in `scripts/verify-windows-resumable-tasks.ps1`. Run only the focused inputs in the coordinated Windows harness. Do not invoke the full suite or start a gated fixture without deadlines, owned-process cleanup and a final wait.

- **two_joins:** exact stdout lines 21, 41, 21, -41, -21, -1, 21, 41, two-joins-clean, main-return, second-drained. Exactly two division-by-zero task diagnostics. No later argument, consumer or middle-body print. Confirm the Arc baseline at every checked point.
- **two_race:** exact stdout `100 second deliveries`, empty stderr. Preserve every count, cancellation and ownership assertion.
- **two_workers:** baseline → first dormant → second dormant → second released. First pending thread IDs match baseline. At PC2 the default PE must return the first target worker (baseline minus one, no fresh IDs). Record the VM inventory separately. No unexpected second resume or stderr.
- Check the same-source flag-off rejection and unchanged old controls. Authenticate the newly linked COFF against its runtime source. Keep receipts for source VM, cold archive and default self-linked Win64 PE separate.

## Foshan Windows x64 combined B1 receipts — isolated, never default

- Tested code `af3df87a8def3a602c1562e6cc61afe5c1ecc9d3`; MSVC runtime COFF SHA-256 `0901ea81c4aef4f6ef6e20e84667427759d1291015a3b2177b914364003b56c4`. Enabled CLI SHA-256 `9b4f0da52ca1f35bd7731326df0bdc1c84901cc08a4dd1f1c31bcee4cd4e9d14`.
- Targeted enabled Rust checks: 4 retained child checker, 8 Unit checker, 5 archive, 1 mutation test (19 invalid graph variants), 7 scheduler incl per-PC ticket/release with spills, and 3 native descriptor tests, all passed. The bounded C-only companion tests additionally exercise control dispatch, release, same-handle rebinding, ordinary Join/i32 and full 12-slot sentinels, but C is not the language result.
- Actual `two_joins`, `two_race`, `two_workers` passed in source VM, cold ABI3 (loose source moved out of path), and fresh default self-linked Win64 PE. Exact output, failure/cancellation and Arc assertions from the controls remained. Second gated PC thread inventory was VM 20→20, cold 20→20 and PE 3→2 (first worker actually left). A controls `join`, `limit_drain`, `workers` passed both source VM and PE. The existing deadline control and original signed int32 output 7 were independently run on the identical enabled CLI, in VM and PE.
- Same code with the flag off: three scoped groups 4+8+5 passed, old A/B samples all passed in VM and PE, and the actual emitted B1 archive was rejected by the ABI2 reader before parse/install. Historical enabled A-only ABI3 CLI rejected that same package at semantic recheck (unproved sites) before installation. No newly residual owned processes across the scoped checks.
- This seals the three selected B1 fixtures, not B2/B3, general task results, public default activation, full repository or another platform. Existing source controls and public ABI policy are unchanged.
