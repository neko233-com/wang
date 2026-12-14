## Why

The external timer already has a real Task identity and may have failed before suspension. A nominal Unit observer needs that exact handle, not a new deadline, a synchronous Join or a guessed projection of its expected result.

## What Changes

- Consume each checked root timer's direct observer site once, matching its evaluated handle and its bound or discarded result.
- Authenticate a root-created timer at the existing single-PC native registration gate, including already-published range, capacity and service failures.
- Keep the existing Ready, Cancelled and Failed controls and normal task drain.

## Capabilities

### Modified Capabilities

- `async-await`: private opt-in Win64 external timer observation.

## Impact

Win64 compiler and freestanding runtime only. No new public API, persisted type, callback argument or task ABI. Locally produced continuation deadlines, ordinary scoped timers and the default compiler remain outside this change.
