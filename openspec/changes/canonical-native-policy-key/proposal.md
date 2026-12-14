## Why

The native cache key treats list order and duplicates as changes even though the module policy and pruning interpret these lists as sets.

## What Changes

Canonicalize only exact-name module policy sets in the consumed manifest snapshots used for the native key. Keep semantic checking, actual set membership and other key inputs unchanged.

## Capabilities

### Modified Capabilities
- `build-profiles`: equivalent allow/deny list spellings retain their existing eligible object.

## Impact

Private key framing, Windows regressions and documentation; no authority, CLI or production storage changes.
