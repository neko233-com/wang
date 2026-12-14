## Why

A retained Join status cannot represent a signed child result. The Windows compiler must not run a checked async producer inline or consume a placeholder after failure.

## What Changes

- Lower the coordinated single-site, nonescaping int32 child to the existing Win64 resumable scheduler and terminal gate.
- Preserve a checked caller/producer binding, a distinct control lane and a signed payload. Reject fallback, hosted overrides, plugins, other targets and malformed plans.
- Prove delayed publication, both registration orders, cleanup and capacity rejection without changing the public launcher or creating a waiter thread.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: one checked typed child in the isolated compiler variant, projected to the existing nominal match representation.

## Impact

Private Cranelift lowering and Windows freestanding runtime only. Activation depends on the coordinated checker, VM and archive identity. Not a declaration of general async support or release readiness.
