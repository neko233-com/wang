## Why

The language has checked int32x4 register operations but no concrete binary32 vector type. A first float vector slice must use the same checked intrinsic dispatch in both backends and must not alias either int32x4 or a private packed result carrier.

## What Changes

- Add the concrete float32x4 value type and checked construction, AddFloat32, MulFloat32 and literal LaneFloat32.
- Store four binary32 lanes in the VM and generate native F32X4 instructions in Cranelift. Scalar ingress/egress uses the existing float32 numeric carrier rules.
- Keep new vectors register-only for locals and direct synchronous typed calls; reject type mixing, invalid lanes and unsupported storage, escape or text/equality operations.

## Capabilities

### Modified Capabilities

- `type-system-generics`: a checked four-lane binary32 vector subset.

## Impact

Core types/checker, shared SimdOp, VM values, exact AOT register ABI checks and focused Windows tests. No C runtime, public FFI, private inline-sum ABI, automatic vectorization or FMA changes.
