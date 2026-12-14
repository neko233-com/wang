## Why

An invalid final sample should not erase an otherwise valid numeric range. The VM ignores a single NaN in Math.Min and Math.Max. The native comparison selected the second operand on any unordered comparison. Neither path explicitly fixed the sign when positive and negative zero compare equal.

## What Changes

- Make both argument orders select the numeric operand on standalone Win64. Keep the existing two-NaN bit observation.
- Pin the mixed-zero tie on both paths: minimum is negative zero, maximum positive zero.
- Add an integer-only reference for exact bits, exercised by a Wang consumer on the source VM, source-absent archive VM and a default self-linked PE.

## Capabilities

### Modified Capabilities

- `language-core`: scalar float64 Math.Min and Math.Max edge semantics.

## Impact

Only the two VM builtins in `crates/wang-core/src/builtins.rs` and their freestanding Win64 implementations in `crates/wang-aot/src/runtime_types.c`, the targeted CLI integration test and fixture, math documentation and specification. Rebuild the types object, compiler and application to update existing products. No API, ABI, archive format or dependency changes.
