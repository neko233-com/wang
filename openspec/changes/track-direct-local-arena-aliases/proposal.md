## Why

Ordinary checking already tracks a local Arena.Begin and a directly allocated slot. A direct local copy currently loses the frame origin at Bind, so the same checked End and subsequent Get or Alloc receive different diagnostics depending on which name is used.

## What Changes

- Carry a frame's lexical identity and possible End fact through a new same-type local binding initialized by another tracked identifier.
- Reuse E_ARENA_ENDED and its receiver span. Keep unknown lifetimes and backend support unchanged.

## Capabilities

### Modified Capabilities

- `ownership-memory`: extend the mandatory checked local lifetime rule to direct copies.

## Impact

Only the core ownership flow, focused checker tests, a VM-only source fixture, and the ownership guide. No new syntax, editor protocol, archive or ABI changes. Existing Win64 code generation still does not own copies of arena handles.
