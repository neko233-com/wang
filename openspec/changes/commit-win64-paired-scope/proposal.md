## Why

A scoped callback can deliver two observations: a Ready-only branch and an ordinary blocked sibling. A single publication bit cannot tell whether an interrupted sender may retract either task. The first observation must survive a later failure.

## What Changes

- Bind a dedicated four-slot variant of the existing private descriptor to a checked two-send proof.
- Transfer observations in order, never conflating admitted Failed handles with rejection.
- Close the private transport to wake a missing receive and release only the proved outstanding gates on root failure.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: a bounded native failure tree with two observed children and no sibling cancellation on nested failure.

## Impact

Opt-in Windows MSVC, single checked failure tree only; no public layout, additional scheduler, archive, default or ancestor change.
