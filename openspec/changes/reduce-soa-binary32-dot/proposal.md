## Why

`soa_float` exposes individual numeric rows, and the checked SIMD operations can multiply four rows. Neither gives a consumer a checked dot product with one defined accumulation order across block boundaries and scalar tails. Different regroupings change a score even when every individual product is exact.

## What Changes

- Add a read-only pair of column windows with independent row offsets and one count, using an inline result for all output bits or a range error.
- Extend the existing numeric-column tests and add a small, fixed score and rounding oracle for source, archive and Windows native execution.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `soa`: define the bounds, error priority and binary32 reduction order for the opt-in numeric package.

## Impact

Only the existing Wang module, its focused test, fixture and documentation change. Build a CLI containing the revised package and repackage consumers to use the new function. No raw column, Rust, C, object, ABI, allowlist or backend changes. This does not certify a general deterministic mode.
