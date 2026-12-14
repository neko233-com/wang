## Why

The isolated Unit path only checked the task mask and accepted at most three nonempty words. That loses the distinction between a declared zero scalar, an unused slot, and a required owner; it also rejects the fourth argument of the checked Join migration.

## What Changes

- Require a certified two-, three- or four-slot shape on each checked direct start, even when a previous call already emitted its thunk.
- Validate reserved bits, unused slots and required non-null handles before transferring ownership. Consume this private metadata at registration.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: exact Win64 Unit capture shapes in the isolated compiler.

## Impact

Native lowering, freestanding dispatcher admission and local tests only. No new source API, frame size, argument encoding, public ABI, archive format, hosted route or default language switch.
