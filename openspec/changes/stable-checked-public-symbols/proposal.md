## Why

Executable mN indices, import aliases and archive paths are not durable public identities. Two same-named dependencies may be different package versions or Git commits.

## What Changes

- Add a separate checked-source stable-symbol query using explicit manifest and declaration namespaces.
- Verify real lock and installed Git provenance without normal build cache mutation.
- Reject old archive scope rather than translating its transient paths or trusting its display metadata.

## Capabilities

### New Capabilities

- `stable-public-symbols`: versioned checked-source public identities.

## Impact

No change to language execution keys, private symbols, old symbol queries, archive ABI or device integrations.
