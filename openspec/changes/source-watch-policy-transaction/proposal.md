## Why

Source watch checks each rebuild under the new manifest but only sends its program. The runtime retains the initial allow set, so a successfully narrowed process can later reuse a capability without committing the narrowing.

## What Changes

- Bind the checked program and effective module allow set in one source-watch candidate.
- At VM installation, accept only equal or narrower permissions; restore the old policy and program on rejection or initializer failure.
- Keep archive/host publications, hot state migration semantics and already-running frames unchanged.

## Capabilities

### Modified Capabilities
- `module-gating`: add atomic and monotonic source-watch policy installation.

## Impact

Source watcher, VM publication/load path, local tests and documentation. No package, C ABI or native build change.
