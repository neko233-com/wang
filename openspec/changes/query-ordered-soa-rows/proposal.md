## Why

The existing particle draw example orders a column of row numbers without moving simulation state. Callers still have to scan that entire column for each depth or band. They can also receive an index through shared bytes after another owner has edited keys. PLAN A-lib and E01 call for Wang-side ordering and search.

## What Changes

- Add read-only stable permutation validation, binary lower/upper bounds and a closed key range query to the existing `soa.Int32Table`.
- Return absolute index slots, not entity rows or byte offsets, and keep insertion points distinct from invalid inputs.
- Exercise the real particle example without changing its two output lines. Add focused Wang cases and a reproducible batch compared to a linear host reference.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `soa`: validated stable row-order queries on existing packed columns.

## Impact

Production code is confined to `crates/wang-core/stdlib/soa.wang`. The accompanying files are its existing tests, `examples/soa.wang`, `docs/soa.md`, the canonical soa spec and this change. No new package, compiler, native primitive, ABI, dependency or host pointer operation.
