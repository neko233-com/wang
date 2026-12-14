## Why

Two consecutive Unit decisions can reuse the same captured Task without repeating the first predicate, acquiring both arms, or publishing the next owner before the second predicate has actually returned.

## What Changes

- Authenticate exactly two ordered, non-nested selections and their convergence.
- Use the existing Win64 ticket, capture slots, scheduler and one-shot callback controls.
- Distinguish the eight-site owner graph from the eight-site single-Task chain.

## Capabilities

### Modified Capabilities

- `async-await`: opt-in Win64 admission, spill epochs and release for consecutive Unit selections.

## Impact

Private Win64 lowering and runtime only. No public launcher, ABI, default activation, archive change or nested selection.
