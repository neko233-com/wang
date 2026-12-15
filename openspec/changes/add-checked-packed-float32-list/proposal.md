## Why

Typed scalar columns already have fixed storage. Ordinary lists use general slots, so growing a binary32 sequence currently has no checked, explicitly dense representation.

## What Changes

- Add an opt-in, local-only PackedList<float32> with one stable owner, direct aliases, checked element access and fallible geometric append.
- Share checked ownership and layout between VM and native lowering. Preserve generic List, arrays and byte-window restrictions.
- Separate visible payload, capacity, metadata, alias identity and allocation evidence. Do not promote the historical fixed-column measurement into a growable-list claim.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `foundation`: checked packed list places and their growth contract.

## Impact

Checker, checked executable plans, VM, Cranelift lowering, focused tests and language documentation. No new syntax tokens, runtime ABI or external dependencies.
