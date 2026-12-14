## Why

A source-watch poll already reruns project discovery on every changed sample. The lost edit is between sampling and snapshot capture: the poll can see B, discovery can consume C, then an editor can restore B. Using B for a program or rejection based on C suppresses the needed retry. The initial snapshot can likewise acknowledge a manifest saved after discovery.

## What Changes

- Observe the single selected root manifest read (or confirmed synthetic-root absence) in the source-watch CLI path.
- Preserve exact setup errors and checker diagnostics, and bind observations for rejected attempts only to a previously tracked root.
- Keep the same profile checks, entry selection, checked cache conditions and publication policy.

## Capabilities

### Modified Capabilities
- `hot-reload-modules`: root configuration freshness during source-watch discovery.

## Impact

Rust source-watch driver, project discovery and CLI dispatch. No new Wang API or CLI flags. No plugin, hook, dependency resolution, archive, VM installation or native cache changes.
