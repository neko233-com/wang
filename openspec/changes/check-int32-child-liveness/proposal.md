## Why

The private one-child int32 proof currently keeps only captures and therefore
rejects even a single immutable scalar needed after the await. It should
reserve a frame word for an actual lexical dependency, not for every
declaration, and it must not overwrite the typed delivery.

## What Changes

- Compute the direct post-wait use set of immutable prefix int32/bool
  definitions in one checked child consumer. Order selected definitions by
  binding ordinal, independent of which terminal case is delivered.
- Permit up to ten selected locals within the existing private twelve-word
  area. Keep two words exclusively for the child result protocol.
- Diagnose the first read of an eleventh distinct definition. Recheck the
  source, executable cache, selected definitions, use edges and layout.
- Replace only the private S1 rejection of these proved reads. Retain the
  old zero-spill shape, default compiler behavior and existing Unit controls.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: one opt-in int32 suspension may retain proved read-only scalar locals.

## Impact

Only the private compiler, VM and Win64 lanes may consume this shape.
There is no public launcher, archive extension, new thread, release switch
or added ownership permission. No stale ABI3 plan may be reused as proof.
