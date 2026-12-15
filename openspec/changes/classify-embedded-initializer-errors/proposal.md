## Why

Both cold embedding entry points currently classify errors while executing checked globals as compilation failures. A host that declines a configuration request gets a misleading repair instruction although the code was accepted.

## What Changes

- Retain the VM's failure phase through the embedding boundary and map it once for both source and archive loading.
- Exercise a handled nonzero callback result, prior state recovery and a successful application-level error projection.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `embed-value-handles`: classify a failed initialization without replacing existing engine values.

## Impact

`wang-core/src/interp.rs` owns staging. `wang-embed/src/engine.rs` maps statuses; `wang-embed/tests/initializer_status.rs` covers the public calls. Update `docs/embedding.md` and the capability requirement. No C signature, layout, symbol, CLI, watcher, archive version or native runtime changes.
