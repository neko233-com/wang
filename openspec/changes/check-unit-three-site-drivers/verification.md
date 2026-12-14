## Source audit

`pwsh -NoProfile -File ./openspec/changes/check-unit-three-site-drivers/verify-sources.ps1` verifies both original normalized hashes, counts starts and waits, and compares the migrated files character for character after the two approved transformations. It does not start any Wang worker.

## Focused joint checks

With the isolated compiler capability and matching Windows x64 object, use `cargo test -j 2 -p wang-core --test checked_unit_await --lib unit_triple`. The registered-graph test mutates the project's own plan, including a missing site, repeated PC, stale subject/operand, swapped owner, wrong slot, bad edge, masks and writeback. Verify the checked invocation separately from the worker start and reject a different ID, module or name. Recheck the same inputs under flag-off and preserve the old controls.

The following are expected results, not receipts. Use the corresponding controlled Windows harness logic, especially `scripts/verify-windows-resumable-tasks.ps1` for per-stage thread inventory. Never launch an externally gated test without per-stage and overall deadlines, owned-process cleanup and a final wait.

- **chain:** three cancelled waiters at PCs 1, 2, 3 then one completion. Assert observed values 1, -2, 3, empty channel, no repeated delivery and both Arc count checks. Exact stdout lines `three resumed once`, `all spill epochs clean`; exactly two `wang: task panic: division by zero` diagnostics. No later operand or consumer output.
- **chain_workers:** capture baseline and the process thread IDs at `pc1 dormant`, `pc2 dormant`, `pc3 dormant` **before** releasing the corresponding gate. The default PE must have baseline, baseline minus one and baseline minus two threads with no new ID at each stage. Record VM and cold inventory separately. Require only `third released` afterward, empty stderr and no late PC3 body.
- Keep source VM, copied cold ABI3 with loose source unavailable, and default native PE receipts separate. An ABI2 reader must reject the new package before installation. A previous B1-capable ABI3 reader must independently reject the unsupported graph on source recheck. No new archive marker is warranted by this internal route.
