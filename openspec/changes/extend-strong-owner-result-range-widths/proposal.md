## Why

Win64 already executes exclusive ranges over checked integer types, but the local strong-owner proof admits a checked `Result.Try` within only signed 64-bit ranges. Code that processes narrow signed identifiers or unsigned counters hits an unrelated ownership-lowering restriction.

## What Changes

- Admit one checked, nonnested exclusive `int32`, `int64`, `uint32`, or `uint64` range in the existing local strong-owner Result proof.
- Bind both original range operands to the checked range type while preserving the existing compare, cancellation, carrier and cleanup behavior.
- Leave nested ranges, unsupported loops/widths, task and opaque/escaping owners outside this proof.

## Capabilities

### Modified Capabilities

- `ownership-memory`: extend the proven native lexical cleanup path to existing wide scalar ranges.

## Impact

Only the Win64 AOT local strong-owner proof and focused compiler coverage change. No language, VM, ABI, C runtime, or shared scalar graph change.
