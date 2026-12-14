## Why

Legacy byte indexing traps on absence. Callers that accept truncated input need a single checked byte observation that distinguishes a present zero from an absent byte, using the checked scalar Option rather than a user convention or heap wrapper.

## What Changes

- Add `Bytes.TryGetOption(buffer, index)` returning `Option<uint8>` from one bounds-checked read.
- Preserve trapping byte access, range/window semantics and all existing scalar Option boundaries. Do not change Channel or its erased type behavior.

## Capabilities

### Modified Capabilities
- `stdlib-bytes`: typed non-trapping lookup on a byte buffer.

## Impact

Typed builtin dispatch, existing native byte-op implementation and Wang/VM/native parity tests. No new grammar, external C ABI, allocation primitive, or standard-library package.
