# Windows resumable-task process budget

Scope: `scripts/verify-windows-resumable-tasks.ps1` on a Foshan Windows x64 checkout of `32f310967ee63b26cd513d2b0585d13cc08c0428` with this harness change only. No language runtime or general CLI behavior changed.

- Each native build gets 120 s. Each fixture execution gets a 30 s budget including phase-marker reads, capped at 10 s per marker. The existing bounded OS inventory probes are unchanged.
- Drain stdout and stderr concurrently at completion, with a 5 s joint limit. Stderr is read as soon as the process starts, including during phase markers.
- Place each launched process in a private kill-on-close Windows job, using the process handle returned by Start. On success or failure, stop remaining job members, wait up to 5 s for the job to empty and up to 5 s for direct exit, then dispose. There are no process-name matches. Job assignment follows process creation; this is a test harness for Wang fixtures, not an isolation boundary for hostile subprocesses.

## Focused receipts

1. `pwsh -NoProfile -File tests/verify-windows-resumable-process.ps1` passed: build timeout, execution timeout, missing-marker timeout, 262,144 stderr bytes before a valid marker, and a held pipe after direct process exit. The latter case verified the descendant PID and creation time, forced the drain deadline and confirmed exit through the retained process handle. The synthetic sleepers also self-expire.
2. From PowerShell with `$cli` set to the source-built CLI (SHA256 `18D92CF70A2DDCBF92940DC32CC018C888821906C3DD458AEF23F35E40886836`), `./scripts/verify-windows-resumable-tasks.ps1 -Wang $cli -Fixtures join,workers -Modes VM,PE -Rounds 1` passed in both modes. At 128 dormant frames the actual thread identities remained unchanged: VM 20 → 20 and PE 2 → 2. CLI digest and caller's WANG_AOT_CC were checked before and after. The existing per-fixture output directories and artifact-kind checks were retained.

This run did not execute Hosted, other fixtures, whole-repository or cross-platform suites.
