## Why

The checked counter and nested header types have eight-byte logical alignment. A multiple-of-eight stride alone does not show that a packed local stores those values at aligned addresses. Refusing those rows also blocks real contiguous arrays of these small POD records.

## What Changes

- Record the checked alignment in the local storage plan and reject any element without a recursive POD proof.
- Store eight-byte-aligned local rows in an independently aligned VM slab and in checked Win64 stack slots. Keep the existing four-byte path and index/assignment semantics.
- Verify actual alignment and exact byte stride without exposing row addresses or adding a public view type.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `foundation`: physical eight-byte alignment of bounded packed locals.

## Impact

The scope is one nonescaping synchronous local of at most eight rows. There is no change to general arrays, reference members, container ABI or the four-word value carrier.
