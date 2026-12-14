## Why

Five Wang fixtures use ordinary synchronous operations. Treating their functions as
future task producers would change return types, entry points and cancellation.

## What Changes

- Use ordinary functions and direct calls for the hotpatch entry, keyword example
  and ordered arithmetic. Use explicit blocking joins in both cancellation fixtures.
- Detect evaluation of a later argument independently of entering its callee.
- Do not change the compiler, scheduler, existing task launch APIs, or public ABI.

## Capabilities

### Modified Capabilities

- `async-await`: preserve the existing observable behavior of synchronous callers
  when removing redundant async syntax.

## Impact

Only the five Wang sources identified in the design and this change record.
