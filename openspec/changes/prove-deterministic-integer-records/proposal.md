## Why

A deterministic frame could call the scalar MINSTD step, but could not reuse
the bounded sampler already used for [spawn selection](../../../examples/replay_spawns.wang).
The proof rejected its result type, construction, field reads and signed
width conversions. Moving sampling outside the frame or copying the algorithm
would split the state and budget decision from its consumer.

## What Changes

- Add a narrow result and conversion proof only to `@Deterministic`.
- Require it on the unchanged Wang `draw_below` body. Check a consumer
  using all three fields. Reject hidden effects through compiler checks only.
- No new RNG API, change in stream, runtime, unchecked cast or ABI.

## Capabilities

### Modified Capabilities

- `effect-contracts`: verify checked integer records and signed 32/64-bit conversions.
- `stdlib-minstd`: permit reuse of the bounded draw in a checked deterministic frame.

## Impact

Affected files: the Wang core effect pass and focused Rust checks, the
MINSTD declaration and a small Wang consumer, their guides and these
specifications. Existing unannotated applications need no migration.
Other effect promises stay conservative. This is a PLAN P0 determinism
slice, not a general deterministic mode.
