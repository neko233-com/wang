## Why

A call that takes a temporary strong handle and immediately returns its downgrade should not keep a payload alive. The VM releases its argument vector, but the existing checked direct-call proof does not identify fresh arguments when a helper returns Weak. The native caller can therefore miss cleanup of the last strong argument.

## What Changes

- Recognize a direct built-in downgrade at every executable return of a non-retaining synchronous observer.
- Reuse the caller's existing cleanup positions, including mixed fresh and borrowed arguments.
- Check last-owner expiry, live upgrades, early returns and absence of permission for unproved calls.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ownership-memory`: normal return of a direct weak observer of signed 64-bit owners.

## Impact

Only checked IR, targeted fixtures and ownership documentation. No syntax, public API, layout, ABI, VM, native emitter or runtime object changes. No broader permission for Result.Try or scalar Option.
