## Why

A scoped conditional worker obtains its independent right-hand Task from a channel that will later carry its own observer. Treating it as a fresh empty handoff could expose the wrong Task or leave the root awaiting an acknowledgement forever.

## What Changes

- Bind the checked seed, authenticated callback and observer transfer to a single scope.
- Keep the real acknowledgement ahead of the first selection marker even on synchronous capacity rejection.
- Authenticate the branch before linking only its elected waiter.

## Capabilities

### Modified Capabilities

- `async-await`: private Win64 seeded selection and exact failure obligations.

## Impact

Guarded Win64 compiler and private runtime only. No change to ordinary launchers, ABI, public syntax, other platforms or default enablement.
