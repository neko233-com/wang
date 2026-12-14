## Why

The host receives both an iterator key and an item in one call, and a Wang extern can pass several strings to a single callback. Each string must remain independently readable for its documented interval. The per-value scratch conversion did not provide that guarantee for a group.

## What Changes

- Prepare iterator pairs in separate engine-owned slots before publishing either output or advancing the cursor.
- Borrow immutable Wang arguments for the native callback and copy a successful string return while the arguments remain live.
- Check both boundaries through public ABI calls, including an independent C host.

## Capabilities

### Modified Capabilities
- `embed-value-handles`: simultaneous strings in host value iteration and host calls.

## Impact

Wang Embed only. No changed C symbols, layouts, status codes, ABI version, value kind mappings or registry ownership. No reentry, concurrent access or extended string lifetime is introduced.
