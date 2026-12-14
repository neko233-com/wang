## Source audit

`pwsh -NoProfile -File ./openspec/changes/check-unit-three-site-drivers/verify-sources.ps1` verifies both original normalized hashes, counts starts and waits, and compares the migrated files character for character after the two approved transformations. It does not start any Wang worker.

## Focused joint checks

With the isolated compiler capability and matching Windows x64 object, use `cargo test -j 2 -p wang-core --test checked_unit_await --lib unit_triple`. The registered-graph test mutates the project's own plan, including a missing site, repeated PC, stale subject/operand, swapped owner, wrong slot, bad edge, masks and writeback. Verify the checked invocation separately from the worker start and reject a different ID, module or name. Recheck the same inputs under flag-off and preserve the old controls.

The following are expected results, not receipts. Use the corresponding controlled Windows harness logic, especially `scripts/verify-windows-resumable-tasks.ps1` for per-stage thread inventory. Never launch an externally gated test without per-stage and overall deadlines, owned-process cleanup and a final wait.

- **chain:** three cancelled waiters at PCs 1, 2, 3 then one completion. Assert observed values 1, -2, 3, empty channel, no repeated delivery and both Arc count checks. Exact stdout lines `three resumed once`, `all spill epochs clean`; exactly two `wang: task panic: division by zero` diagnostics. No later operand or consumer output.
- **chain_workers:** capture baseline and the process thread IDs at `pc1 dormant`, `pc2 dormant`, `pc3 dormant` **before** releasing the corresponding gate. The default PE must have baseline, baseline minus one and baseline minus two threads with no new ID at each stage. Record VM and cold inventory separately. Require only `third released` afterward, empty stderr and no late PC3 body.
- Keep source VM, copied cold ABI3 with loose source unavailable, and default native PE receipts separate. An ABI2 reader must reject the new package before installation. A previous B1-capable ABI3 reader must independently reject the unsupported graph on source recheck. No new archive marker is warranted by this internal route.

## Foshan integrated B2 receipt

- Code reviewed and run at 410c7a6349463660a949ce0cb3eb1e322d0eacba. Experimental COFF SHA-256 55D3FB5D8946041147A1DADB771766601863D6B85A650DE647C3D47C739F17C9; opt-in CLI 9819703BBAC18A6BCBA39D60ABF63EE106B54D84E742C30D05CD9D17DF8237E4; same-source flag-off CLI 622C1DE486B9EAC709AB5CAB4C91325A0CCF7E090EABDA5008001F089355C6F9.
- Windows-only local focused Rust: 4 signed/scoped child, 11 source Unit, 6 archive, 2 graph, 8 scheduler, 5 native lowering tests (36 total). The same-source flag-off checks passed 4 + 11 + 6. The independent MSVC probe authenticated each captured target, cancellation and stale ticket before this combined check.
- Both migrated fixtures passed source VM, separate built archive without the loose source, and self-linked Win64 PE. The cold harness removes only the exact ordinary install notification from the comparison. The chain printed two expected summary lines with precisely two intended divide-by-zero task diagnostics; chain_workers printed only its release marker after all gates. No new process was left running after each group. The three gated PCs measured VM 20/20/20, cold 20/20/20, and native 4/3/2 with no newly created thread ID at those stages.
- The unchanged one- and two-site comparison fixtures passed VM and PE, plus targeted deadline behavior and signed int32 output of 7. Both original legacy chain fixtures passed VM and native with the flag off. ABI2 rejected the real B2 archive before parsing or installation; the prior B1 ABI3 reader rejected it during source reproof at the driver launch, before installation and without reaching PC3. These are separate compatibility checks.
- Two fixtures are added to the B1 inventory (9 of 29 continuations migrated in laboratory sources). No change to default activation, published ABI, main, full Windows or any cross-platform gate. Eight-PC B3 and the remaining inventory are not covered by this receipt.
