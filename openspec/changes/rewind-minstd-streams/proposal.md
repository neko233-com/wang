## Why

A replay client can jump ahead from the seed, but cannot directly back up from its latest state using the per-event raw step counts. The first spawn in the existing example consumes three steps, not one.

## What Changes

Add a pure Wang raw-step inverse and replay two spawn events after undoing them in reverse order. Preserve forward APIs, sample outputs and failure semantics.

## Capabilities

### Modified Capabilities
- `stdlib-minstd`: deterministic reverse jumps from explicit valid states.

## Impact

The minstd source, focused tests, replay_spawns example, minstd user guide, module spec and this change only. No compiler, runtime, manifest or layout changes; no general game rollback or security claims.
