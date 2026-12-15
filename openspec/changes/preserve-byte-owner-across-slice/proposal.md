## Why

A caller saving a byte snapshot before patching or growing its local buffer currently loses the same permission as a caller exposing a raw alias. A copy shares no storage and should not cost the original owner its existing proof.

## What Changes

- Preserve an existing original owner proof for the checked copying byte method, including a valid empty range.
- Continue to account for both bounds, previous aliases and aliases on any reaching path.
- Keep the returned buffer outside the accepted origins for scoped windows and growth.

## Capabilities

### Modified Capabilities

- `language-core`: mandatory ownership for byte snapshots and checked scopes.

## Impact

One ownership walk, focused checker and Wang consumers, and the scoped-window guide. No new intrinsic, runtime asset, allocator, data layout or ABI.
