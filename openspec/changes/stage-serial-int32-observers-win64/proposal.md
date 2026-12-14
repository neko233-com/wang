## Why

A single checked signed-child ticket cannot be reused as a new launch lease.
Two consecutive awaits must transfer ownership without a gap, while retaining
a previous failure or independent child cancellation as part of the final result.

## What Changes

- Add an explicitly compiled Win64-only v1 entry, entry check and consume check.
- Keep the old resume frame and scheduler. Stage new scalar values separately;
  arm the next real child before permitting dispatch.
- Add isolated C lifecycle checks and a real generated-thunk cancellation witness.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: private Win64 execution of two checked serial signed children.

## Impact

Only the private S3 freestanding image defines these three new symbols.
No public launch, shipped COFF, default compiler behavior, archive or linker
fallback is introduced. The matching checker, VM and emitter are separate lanes.
