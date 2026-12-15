## Why

A successful integer recovery from `any` can preserve the mathematical value yet leave a VM value in the wrong integer family. Equality can hide the difference; ordered comparisons cannot. Native recovery currently proves only signed literals to signed destinations.

## What Changes

- Restore the written integer family before the consuming expression. Require an exact numeric fit, not a truncating static cast.
- Extend native evidence to checked unsigned literals and direct local aliases using the same fit rule. Refuse uncertain origins at compilation.
- Cover ordered comparisons, typed-list reads and upper-bit boundaries without changing the representation of lists or erased values.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `type-system-generics`: R10-any integer recovery.

## Impact

Compiler and VM only. No new syntax, API for Wang programs, editor token, object format, layout, FFI or host ABI. No portable dynamic tag is added to native `any`.
