## Why

The C# owner called native initialization without checking the ABI. It retained every delegate ever submitted even though the native registry retains only one callback per name plus one diagnostic callback. A long-lived instance could therefore keep retired scene objects reachable.

## What Changes

- Require ABI v1 before creating an engine.
- Keep only the currently registered callback per exact name and the current diagnostic callback. Preserve roots during registration, managed/native calls and teardown.
- Reject empty, NUL-containing or invalid UTF-16 registration names and null host functions. Clearing the diagnostic callback remains supported.

## Capabilities

### Modified Capabilities

- `engine-runtime`: the official managed wrapper's ABI admission and delegate lifetimes.

## Impact

No native export, configuration layout, value mapping or dispatch change. No new concurrency, library unloading or Unity target guarantees.
