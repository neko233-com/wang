## Why

Float32x4 has a real native register representation but cannot move packed binary32 lanes to or from a Wang byte buffer. Converting each lane through the public scalar float bridge loses raw NaN payloads and prevents direct vector memory operations.

## What Changes

Add checked LoadFloat32 and StoreFloat32 on bytes. Use the same 16-byte range proof and operation order as integer vectors; keep float and integer vector types distinct. Raw load followed by store preserves all four binary32 words.

## Capabilities

### Modified Capabilities

- `type-system-generics`: checked binary32 vector byte access.

## Impact

Shared SimdOp, VM packing, Cranelift memory instructions and checked capability docs. No new view lifetimes, raw pointers, layout API, external ABI, effect guarantee or C runtime.
