## Why

Binary64 context was replacing the checked target of an explicit binary32 cast, so narrowing could disappear altogether. Both runtime paths also rounded a typed integer through binary64 first, losing information at binary32 midpoints.

## What changes

- Keep the checked cast's binary32 target and original operand category until execution.
- Round directly to binary32, including in a later binary64 context, without changing the scalar ABI.
- Pin source, real archive VM and standalone Cranelift Win64 results to independent golden bits.

## Capabilities

### Modified Capabilities

- `type-system-generics`: Specify explicit statically typed binary32 conversions.

## Impact

Wang checker resolution, interpreter and Cranelift scalar cast lowering. No syntax, editor tokens, runtime import, dynamic cast, implicit conversions, task policy or text parser changes.
