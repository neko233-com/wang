## Why

Binary consumers currently must buffer a complete payload or build their own retained prefix state to find exact byte markers across incoming chunks. String search does not preserve arbitrary binary data.

## What Changes

- Add an opt-in Wang matcher in the existing binary package.
- Match exact bytes across caller windows without retaining payload bytes.
- Preserve overlapping matches and explicit per-call and absolute cursors.

## Capabilities

### New Capabilities

- **binary-stream-search**: Bounded exact streaming byte pattern search.

### Modified Capabilities

None.

## Impact

Adds Wang code, scoped tests and documentation only. No module dependencies, registry entries, host I/O, or policy changes.
