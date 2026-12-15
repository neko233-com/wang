## Why

Win64 already executes exclusive ranges over checked integer types, but the local strong-owner proof admits a checked `Result.Try` within only signed 64-bit ranges. Code that processes signed 32-bit identifiers hits an unrelated ownership-lowering restriction.

## What Changes

- Admit one checked, nonnested exclusive `int32` or `int64` range in the existing local strong-owner Result proof.
- Bind both original range operands to the checked range type while preserving the existing compare, cancellation, carrier and cleanup behavior.
- Leave unsigned and smaller signed widths, nested ranges, unsupported loops, task and opaque/escaping owners outside this proof.

## Capabilities

### Modified Capabilities

- `ownership-memory`: extend the proven native lexical cleanup path to existing signed 32- and 64-bit ranges.

## Impact

Only the Win64 AOT local strong-owner proof and focused compiler coverage change. No language, VM, ABI, C runtime, or shared scalar graph change.
