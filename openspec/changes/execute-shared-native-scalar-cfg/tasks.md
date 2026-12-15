## 1. Implementation

- [x] 1.1 Expose the verified graph by borrowing the original function's checked cache.
- [x] 1.2 Preflight the entire acyclic scalar subset and consume its slots and edges in Cranelift.
- [x] 1.3 Add compiler-route and healthy fallback controls.

## 2. Targeted Windows verification

- [x] 2.1 Verify the actual Cranelift branch, scalar operations and fallback routes, plus exact checked-body identity.
- [x] 2.2 Compare the healthy fixture through source, isolated source-free ABI 2 and a fresh default self-linked Win64 image with plugins off.
- [x] 2.3 Validate the change and foundation specification in strict mode.

See [verification.md](verification.md) for measured scope and hashes.
