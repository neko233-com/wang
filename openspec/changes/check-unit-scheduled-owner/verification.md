## Focused checks

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-scheduled-owner/verify-source.ps1`. The source-only groups are `cargo test --offline --locked -j2 -p wang-core --lib --test checked_unit_await -- unit_range_` and `unit_select_scope_` for the existing two-channel Job. The six scheduled cases use `unit_range_scheduled_`. Recheck the disabled compiler separately.

Expect targets 0xe24f0034, edges 0x602, active alternate mask 0x03 and PC2 budget order 3,2,1,0. Only the signed I32 sum is written back. PC2 retains mask 7 on repeat and drops the counter on exit to mask 6. The first observed scores are -10, -11, 12, 13; the committed sums are -10, -21, -9, 4. No committed scalar from this observer belongs to the second one.

## Bounded gate oracle

Do not run the source unattended. Use a fresh working directory and a separate deadline for each transition. Each release below creates a file with the prefix `scheduled-release-` only after its preceding stdout lines.

1. `scheduled baseline`: release `first`.
2. `scheduled alternate pending`: release `alternate`.
3. -10, -11 and `scheduled primary pending`: release `primary`.
4. 12, 13 and `scheduled exit pending`: release `final`.
5. `scheduled converged`, then the second `scheduled alternate pending`: the parent is waiting for its child, which observes the held task. Release `scope`.

Expect only `scheduled inherited cancel drained` afterward, no stderr, and zero exit. The native parked thread inventory should fall 5, 4, 3, 2 and then remain at 2 with the fifth target held. On failure release outstanding gates and reap only the owned process in a finally path. Check no leftover workers.

## Combined Foshan Windows receipt

Tested source d64b236328811ba856838be2bc72c9cfd3f8a7ca, exact private runtime COFF 33A256FA8B40002F62124324BDD7DC66C4487365DA244C62BA49F3BD729307AD, enabled CLI 4F694F57D0D5CC2733E89E7A4FE6D39839769D63731BE624753A9DB227C24206. Scheduled and earlier range checker groups, D2 privates, controlled VM scheduled queue and Win64 scheduled plus parity lowering passed. A separate C probe checked actual one-shot parent, alias denial, simulated missing TLS, a real capacity rejection and retained independent held Task. The full unchanged control conversion ran through source VM, source-absent cold and self-linked PE with exact markers and resource teardown. Real PE had 5,4,3,2,2 threads; the last boundary supplies proof the parent physical thread is gone (paired queue test checks actual waiter), the external holder is still separately releasable, and scoped cancellation does not cancel it. Archive BACE63FEAD3F6C2F41086E16B45FD90A4FFB29E2D4A172045EA290E6F56DCDF7. Prior enabled c1 ABI3 refuses reproof before install and public W27 disabled ABI2 refuses the header. No owned process residue. Not a same-source default rebuild, generic callback protocol, timer migration or production feature activation.
