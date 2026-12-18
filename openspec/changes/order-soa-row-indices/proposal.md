## Why

A particle's draw order can change without changing its simulation slot. Sorting just one position column breaks the relationship to velocity and other data. Sorting the entire table also changes identity for callers that already hold row numbers. The SoA package has bulk updates but no ordered row index.

## What Changes

Add a stable signed-key row index over one selected window. Use an existing output column as the workspace. Add a depth-order assertion to the current particle example without changing its output.

## Capabilities

### Modified Capabilities

- `soa`: stable ascending or descending row indices with full preflight.

## Impact

Only `crates/wang-core/stdlib/soa.wang`, its `tests/soa.test.wang`, `examples/Soa.wang`, `docs/soa.md`, `openspec/specs/soa/spec.md` and this change. No new package, table layout, compiler, FFI or replay-format changes.
