## Why

Int32Table.try_add_scaled permits the same source and destination column, but both its packed prefix and scalar suffix read the same original payload twice in that case.

## What changes

After the existing column, shape and interval checks, an exact same-column operation reuses its original loaded operand. Distinct source and destination columns still read the two payloads in their original order. Both use the original multiplication, addition, signed wrapping and store.

## Impact

Only the existing SoA Wang implementation, one healthy fixture and this scoped change. The particle replay example already uses try_add_scaled and remains unchanged. No new API, compiler/ABI gate, module requirement, reordering, timing claim or allocation policy.
