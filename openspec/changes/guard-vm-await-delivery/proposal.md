## Why

The VM used the same empty slot for ordinary synchronous execution and for a
consumed resume event. A stale continuation certificate, a replayed await, or
a synchronous projection in place of the expected Join could silently call
Join again. A checked delivery must never turn into permission to block.

## What Changes

- Bind a single, move-only delivery state to the checked VM resume site.
- Fail before a missing, mismatched or second consumer can run an ordinary
  await, and release captured target pins before publishing the waiter.
- Cover both a valid suspension and deliberately inconsistent in-memory IR.

## Capabilities

### Modified Capabilities

- `async-await`: internal one-shot consumption of VM resumable Join results.

## Impact

Only the threaded VM and its existing scheduler. No public syntax, native
ABI, archive format or launcher changes. This is not typed async activation.
