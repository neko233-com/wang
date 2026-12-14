## Why

A typed observer inside an exclusive signed range must consume the same captured target once per iteration, not replay the root prefix or treat a cancelled target as cancellation of the observer.

## What Changes

- Reuse the finite three-PC range and optionally its proved lexical break.
- Couple the induction spill to the scheduler's repeat budget on every registration.
- Bind the break permission to the checked LoopId, separate from the trip count.

## Capabilities

### Modified Capabilities

- `async-await`: private opt-in Win64 Unit range with immutable outer state.

## Impact

Only the opt-in native lowering, freestanding scheduler validation and fixtures. No public launch, status, ABI, driver, archive format or default change.
