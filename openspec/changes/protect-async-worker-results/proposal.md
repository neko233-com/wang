## Why

A named async worker with an `int32` result can currently be detached with no result channel, or reduced to a synchronous function value. Neither path can carry a future typed task outcome.

## What Changes

- Project the body result of a resolved free-function call independently of contextual coercion.
- Reject erasing non-void async workers through function values or untyped task targets. Preserve direct calls and existing unit continuations.

## Capabilities

### Modified Capabilities

- `async-await`: add a checked result boundary without enabling typed scheduling.

## Impact

The source checker now rejects previously unchecked aliases and result-dropping launches. No VM, native, archive-format or public type change.
