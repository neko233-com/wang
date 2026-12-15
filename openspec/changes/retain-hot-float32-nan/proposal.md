## Why

A valid hot float32 NaN currently rejects an otherwise compatible replacement. The migration validator compares the retained carrier to its numeric round trip, but NaN cannot equal itself.

## What Changes

- Preserve an existing NaN only where prior and candidate checked slots are both float32.
- Keep unsupported float64 NaN or inexact finite narrowing refused; a cold load keeps its independent initializer.

## Capabilities

### Modified Capabilities

- hot-reload-modules: retaining a float32 slot through a preserving VM update.

## Impact

Only preserving VM migration and its focused tests. No bit API, arithmetic, layout, serialization, native ABI or shared-handle changes.
