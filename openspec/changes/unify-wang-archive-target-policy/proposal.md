## Why

The archive writer, CLI, plugin host and generic VM encoded deployment using separate string rules. Native compiler triples are a different identity; adding OS spellings to the ABI-2 source archive would change existing compatibility.

## What Changes

- Introduce one checked deployment enum and explicit consumer role policy at the existing archive boundary.
- Reuse it for CLI library packaging, archive decode, desktop plugin load and Embed cold/hot entry points.
- Pin unchanged wire tags, legacy defaults, mobile preflight and Windows role differences.

## Capabilities

### Modified Capabilities

- `mobile-hot-update`: shared archive target admission without changing current platform promises.

## Impact

No ABI, pack manifest, C API or native target triple change. No new SDK, platforms or target identifiers. Verify core, plugin and existing Embed on local Windows only.
