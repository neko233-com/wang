## Why

Games and asset tools need read-only access to a range of pooled or tightly packed binary32 values without copying the range or exposing raw mutable storage.

## What Changes

- Introduce `owner.ReadSpan(start, count)` for a checked local `PackedRead<float32>` bound to one nested lexical block.
- Enforce extent and lifetime in a shared checked plan. Prevent all writes and growth on the same owner while that range is live.
- Preserve existing scalar, ordinary List, lifetime, capability and binary ABI behavior. There is no general read/write view or cross-call borrow.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `foundation`: checked lexical read windows for packed binary32 data.

## Impact

Checker and private plans, VM and Cranelift lowering, language guidance and focused Windows validation. No parser syntax, type slots in public signatures, or object changes.
