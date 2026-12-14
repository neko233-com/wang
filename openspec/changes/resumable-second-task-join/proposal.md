## Why

The bounded launch already releases its worker before the first Task join, but cannot yet preserve a live scalar and owned reference at a second Task join.

## What Changes

- Extend the existing experimental launch with two checked sequential Task-join instructions, without changing ordinary calls or adding a new launch mode.
- Preserve a fixed bounded spill payload and keep one logical task, capacity slot and process ticket across both readiness epochs.
- Keep unsupported suspension control, ownership, targets and structured cancellation explicitly outside the contract.

## Capabilities

### Modified Capabilities

- `async-await`: bounded two-PC Task-join continuation.

## Impact

Shared checked continuation descriptor, VM scheduler, Cranelift step functions and Win64 runtime resume transitions. No persisted ABI, source grammar, linked scope or new public builtin.
