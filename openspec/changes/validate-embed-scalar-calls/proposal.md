## Why

A typed Wang function can also be invoked by name through an embedding host. Decoding an ABI value establishes its representation, not that its kind or width matches the selected parameter. The host entry must do this check before dispatch rather than rely on a particular VM execution tier or a native callback.

## What Changes

- Check argument count and declared scalar kinds and ranges at the Embed call boundary.
- Normalize float32 inputs before invocation. Keep existing errors for unsupported signatures, unavailable values and stale handles.
- Check preserved result slots, handle ownership and absence of user effects through the public ABI and a matching C11 host.

## Capabilities

### Modified Capabilities
- `embed-value-handles`: host scalar call admission and result ownership.

## Impact

No change to ABI structs, numeric status values, DLL exports, Wang source casts, ordinary VM calls or handle registries. A caller relying on an incorrect arity, tag or out-of-range value must pass the declared arguments using the documented channels.
