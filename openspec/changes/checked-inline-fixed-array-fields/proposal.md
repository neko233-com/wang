## Why

The language has packed value records but rejects fixed-length field types such as [float32; 2], leaving data-oriented layouts to repeated scalar declarations or heap arrays.

## What Changes

Allow bounded immutable fixed arrays directly as fields of value structs. Accept exact-length literals and immediate constant-index scalar projection. Keep old dynamic arrays distinct, and reuse the checked four-word packed record layout.

## Capabilities

### Modified Capabilities

- `type-system-generics`: type-distinct inline fixed fields.

## Impact

Type parser/editor visitor, checked layout and field IR, and execution in VM and Cranelift. No standalone fixed array storage, dynamic index, mutation, generic array type parameters, heap fallback or external ABI.
