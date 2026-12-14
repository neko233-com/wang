## Why

The VM executes checked structured statements, but still walks expression operands and allocates lexical name maps on calls. A first private register tier should execute the real checked program for a bounded scalar family, without rebuilding a frontend or publishing incompatible bytecode.

## What Changes

Lower eligible synchronous bool and signed int64 Wang helpers into verified private registers. Use real branch, short-circuit, direct-call and return instructions. Keep unsupported bodies and sensitive published execution modes on the existing path.

## Capabilities

### Modified Capabilities

- `foundation`: bounded executable scalar register tier.

## Impact

Checked Body/Compute/Call consumers, VM dispatch and analysis stats. No source grammar, native lowering, archive format, tooling bytecode API or general coverage claim.
