## Why

A repeat can preserve immutable roots without allowing a body to change any of them. A guarded accumulator needs more: the value at the taken exit is not necessarily the value at the end of the textual loop. Exposing all frame words as mutable would let a scalar update redirect another wait or overwrite an owner.

## What Changes

- Certify one typed, initialized root accumulator for an exclusive bounded Unit range. Check every local Store, its ordered operands and helper effects against both the executable cache and fresh lowering.
- Separate the retained byte and owner-free signed kernels from the read-only profiles, including admission, release, break and fault checks.
- Keep one exact migration of each original launch and the unchanged original controls.

## Capabilities

### Modified Capabilities

- `async-await`: single-slot writeback on guarded Unit continuations.

## Impact

Isolated Windows compiler and matching runtime only. No general assignment permission, persisted frame, public ABI, archive version or default change. Multiple writable slots, arbitrary destinations and alternate targets remain outside this certificate.
