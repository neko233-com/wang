## Focused checks

From the repository root run `pwsh -NoProfile -File ./openspec/changes/check-unit-local-deadline/verify-source.ps1`. This verifies the exact conversion without executing Wang. Use `cargo test --offline --locked -j2 -p wang-core --lib --test checked_unit_await -- unit_local_deadline_` in the coordinated Windows assembly. Check disabled rejection separately. The source requires one owned producer, no captured Task, one terminal PC, no spill and three disjoint direct starts over the same channel and Arc.

## Acceptance oracle

Bound each process, wait for exit and reap only the owned process on failure. Compare actual source VM, cold package without source and matching native PE; require success, restored Arc count, exact 233/233/-1 observations and no leftover workers. The expected stdout is not a test receipt:

```
wave prologue
frame activated
wave prologue
cooldown expired
wave prologue
invalid cooldown stayed failed
```

Inject a separate failed admission with no signal in the private protocol. It must not consume any prior receipt, block indefinitely or masquerade as a real failed timer. Preserve ordinary blocking Receive, the legacy local deadline path and the external-timer controls.
