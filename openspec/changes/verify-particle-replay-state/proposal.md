## Why

Two weighted coordinates can hide errors in individual particles. An x change of +2 in row 0 and −1 in row 1 contributes zero. A final velocity change cannot affect any subsequent position.

## What Changes

Check all 32 integer cells after each update of the existing eight-particle fixture before checking and emitting its moments. Report the first bad field and row. Keep the healthy output and input interface.

## Capabilities

### Modified Capabilities
- `soa`: exact frame-level state oracle in the fixed replay example.

## Impact

Only `examples/particle_replay.wang`, `docs/soa.md`, the soa spec and this change. No library or runtime API, command, persisted format, benchmark, engine or general determinism claim.
