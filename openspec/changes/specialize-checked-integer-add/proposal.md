## Why

A checked scalar template could select or forward a parameter but could
not add two concrete integers. Extend B04 without broadening erasure.

## What Changes

- Accept the exact closed one-type free-function addition shape.
- Reuse checked integer addition, wrapping, and concrete private calls.
- Reject unsupported operand shapes and forwarding at ordinary checking.

## Capabilities

- Modified: type-system-generics.
