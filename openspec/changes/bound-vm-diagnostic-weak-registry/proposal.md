## Why

The passive VM registry appended one weak reference per tracked object even without analysis, and discarded dead metadata only on an explicit heap snapshot.

## What Changes

- Compact stale weak entries at an adaptive, proportional threshold.
- Keep snapshot semantics unchanged and eligible diagnostic buffer capacity bounded after a burst.

## Capabilities

### Modified Capabilities

- `ownership-memory`: The VM diagnostic registry must maintain its own weak metadata without collecting values.

## Impact

VM observation only. No language GC, allocator ABI, native runtime, or ownership changes.
