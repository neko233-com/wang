## Static checks

From the root use `pwsh -NoProfile -File ./openspec/changes/check-unit-scoped-deadline/verify-source.ps1`. Compare the original worker control with the 1662-byte LF companion, changing only one legacy launch and one nominal wait projection. In the private joint assembly use `cargo test --offline --locked -j2 -p wang-core --lib --test checked_unit_await -- unit_local_deadline_` and focused backend controls. Exercise renamed bindings, a shifted source, forged service identity, capture reorder, report aliasing, missing or duplicate sends and stale source/IR. Verify the same typed source is rejected without the experimental capability.

## Real gated execution

Use a fresh directory per run with neither barrier present. Bound, wait for and reap each owned child, never kill by image name. Apply the marker ordering of `scripts/verify-windows-local-deadline-resume.ps1` separately to source, cold package without source and the self-linked Windows PE:

1. Observe `timer baseline` and record stable thread IDs before releasing `start-produced-deadline`.
2. Require exactly `deadline prologue` and `scope waiting` in either order. Do not release cancellation after only the first line. Confirm no extra parked thread on the PE, comparing the existing reactor baseline.
3. Release `cancel-produced-deadline` and require `scope cancelled and drained`, zero exit, no extra output and empty stderr. Bound the entire exchange well below the 60000 ms timer.
4. In the VM separately force the root error path and prove an unrelated third timer survives. The main oracle specifically requires the independent service's own Cancel after the child and parent finish. A process exit is not that error-path proof.
