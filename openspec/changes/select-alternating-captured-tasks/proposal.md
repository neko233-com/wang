## Why

A real counted resume loop reused one PC and one ticket but could revisit only one captured Task. It therefore could not wait on independently pending work in its first two iterations.

## What Changes

- Permit the leading checked Task join in a counted range to select two different captured Tasks using an exact existing Boolean match on induction parity.
- Keep one static PC. Derive the selected slot from the already bounded remaining-trip count for each registration, without evaluating user code in a scheduler.
- Reject unproven subjects, arms, slots, descriptors and actual aliased handles before adding waiters.

## Capabilities

### Modified Capabilities

- async-await: bounded alternating captured Task selection.

## Impact

Private same-toolchain selector bits, the native C validator and normalized Windows object, and the existing VM continuation routing. No function signature, frame layout, general Boolean await, ordinary async, or target support change.
