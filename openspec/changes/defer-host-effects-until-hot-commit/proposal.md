## Why

A failed preserving VM replacement restores the old Wang project and globals, but a checked `extern fn` can dispatch to the registered host during provisional initialization. A host may already have changed the application when the candidate later fails.

## What Changes

- Reject a host-bound `extern fn` reached while initializing a preserving replacement of an installed program.
- Keep ordinary cold initialization and explicit post-install calls unchanged.
- Prove the behavior with a real bound Rust host and a Windows .NET/P/Invoke archive reload.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: require committed admission for a registered host call.

## Impact

Only VM dispatch and tests/docs. No new surface syntax, effect annotation, ABI changes, DLL behavior, or general I/O rollback.
