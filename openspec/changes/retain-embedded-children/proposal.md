## Why

A host can own a Wang inventory and inspect its first entry's kind but cannot keep the entry, read its fields, or pass a nested list back into Wang. Returning a token implicitly from the existing getters would leak entries for callers that only inspect the kind.

## What Changes

- Add optional C ABI v1 entry points to retain a child by index or string key.
- Share the selected value's backing cell, not its parent slot. Require an explicit release for every successful retain.
- Preserve existing calls, getters, iteration, result handle and scalar channels.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `embed-value-handles`: explicit child acquisition and independent release.

## Impact

The embedding C header and Rust exports are additive. Older ABI v1 libraries may not expose these symbols. No C# binding, runtime data layout, compiler, package or foreign DLL dispatch change.
