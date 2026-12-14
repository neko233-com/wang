## Why

Native lowering records ownership of fresh text but a scalar comparison or search can finish without consuming that ownership. Repeated queries in a loop can therefore leave additional logical allocations outstanding even though the result has no string lifetime.

## What Changes

- Retire direct, owned string inputs after the six comparisons and five scalar methods, preserving evaluation order, errors and borrowed aliases.
- Compare the same Windows x64 image at two fixed iteration counts, checking the result, aliases and existing logical memory counters.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gc-memory`: specify native lifetime at a narrow scalar text boundary.

## Impact

Only `crates/wang-aot/src/lib.rs`, a Wang fixture, a Windows CLI integration test and related specifications. No ABI, VM, native runtime, allocator, object files or opt-in changes.
