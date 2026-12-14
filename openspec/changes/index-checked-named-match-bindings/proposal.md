## Why

A valid named enum arm such as `Motion.Move(raw) if (raw > 0) => raw` was invisible to `wang editor`. The parser represents a named pattern as a call, so the editor treated the binding like an argument rather than a declaration.

## What Changes

Recognize named case bindings proved by the checker for a self-contained buffer. Keep declaration, guard and result positions together without joining adjacent arms, case names, constructor arguments or discard patterns.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `tooling-lsp`: single-buffer reference and rename selection for checked named enum patterns.

## Impact

The shared Rust editor index, its tests and editor documentation. No source language or wire format change, new command, IDE gitlink update or cross-file rename.
