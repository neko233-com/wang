## Why

An iteration may own one checked mutable root. The read-only Unit protocol rejects its legal writeback; simply dropping the root checks would also allow an iteration to overwrite an Arc or redirect a wait.

## What Changes

- Authenticate a guarded, finite range with either a signed int32 accumulator or a uint8 accumulator and one retained owner.
- Keep checked stores in the compiled body; validate only the committed word, not a second copy of the arithmetic, in the scheduler.
- Restore the previous committed epoch when the iteration cannot rearm.

## Capabilities

### Modified Capabilities

- `async-await`: private native writeback through a checked guarded Unit range.

## Impact

Only the opt-in Win64 compiler and freestanding scheduler. No change to ordinary Join, public launch or type layout, archive encoding, default enablement or hosted fallbacks.
