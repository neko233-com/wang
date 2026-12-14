## Evidence available now

Run `pwsh -NoProfile -File ./openspec/changes/plan-unit-sequential-captures/verify-sources.ps1`. The audit checks normalized source hashes for all six original controls. For B1 it reconstructs the three migrated inputs from exactly two transformations: replace the explicit launcher with the named call; replace each Join/Await prefix with a captured wait and explicit terminal match. It compares the entire text to `crates/wang-core/tests/support/typed_unit_two_*.wang.txt`. It never builds or starts a worker.

## Future behavior checks, not receipts

Use the matching controls in `crates/wang-cli/tests/resumable_task_parity.rs` and the two-worker gate logic in `scripts/verify-windows-resumable-tasks.ps1`. Run only the focused inputs in the coordinated Windows harness. Do not invoke the full suite or start a gated fixture without deadlines, owned-process cleanup and a final wait.

- **two_joins:** exact stdout lines 21, 41, 21, -41, -21, -1, 21, 41, two-joins-clean, main-return, second-drained. Exactly two division-by-zero task diagnostics. No later argument, consumer or middle-body print. Confirm the Arc baseline at every checked point.
- **two_race:** exact stdout `100 second deliveries`, empty stderr. Preserve every count, cancellation and ownership assertion.
- **two_workers:** baseline → first dormant → second dormant → second released. First pending thread IDs match baseline. At PC2 the default PE must return the first target worker (baseline minus one, no fresh IDs). Record the VM inventory separately. No unexpected second resume or stderr.
- Check the same-source flag-off rejection and unchanged old controls. Authenticate the newly linked COFF against its runtime source. Keep receipts for source VM, cold archive and default self-linked Win64 PE separate.
