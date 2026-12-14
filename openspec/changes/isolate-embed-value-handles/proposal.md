## Why

ABI v1 promises engine-local value references. Two populated engines currently issue overlapping local counters and accidentally accept each other's opaque numbers.

## What Changes

Make value identities unique within one loaded Wang Embed library. Ownership remains local to the engine; invalidated/foreign value tokens are refused by the existing APIs without publishing output or invoking Wang for stale arguments. No changes to the public ABI, thread ownership, callback protocol or engine pointers.

## Capabilities

### New Capabilities

- `embed-value-handles`: enforced registry ownership for the stable C ABI.
