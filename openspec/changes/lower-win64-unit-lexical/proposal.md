## Why

A nested Unit decision must restore an outer scalar after a same-named arm binding leaves scope. It must not reinterpret that scalar as an Arc or release the root owner at the inner convergence.

## What Changes

- Verify the two nested ordered selections, both lexical exits, capture classes and exact spill regions.
- Reuse the existing generated cleanup, resumption callback and sole scheduler ticket.
- Reject mismatched serial, single-input and scoped routes before taking ownership.

## Capabilities

### Modified Capabilities

- `async-await`: checked two-level Unit continuations on private Win64 builds.

## Impact

Guarded native lowering and freestanding runtime only. No public API, extra descriptor bit, frame slot, archive flag or default change.
