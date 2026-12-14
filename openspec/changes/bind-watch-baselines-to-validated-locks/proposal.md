## Why

The source watcher can validate one lock and then acknowledge a different version by reading it again while creating the snapshot. New dependencies have no prior poll, and even a prior poll cannot distinguish A → B → A around loading.

## What Changes

- Bind CLI snapshots to the matching source-watch session's exact lock observations for successful builds and checker rejections.
- Align source-watch lock registration with the loader's canonical package key on Windows.
- Reproduce the interleaving using filesystem writes at deterministic boundaries, without running a watcher process.

## Capabilities

### Modified Capabilities
- `hot-reload-modules`: source-watch input evidence.

## Impact

Source watch only, in the core driver, loader, CLI watch calls and parse-cache tests. No change to Build layout, dependency selection, native artifact cache, manifest semantics, file format or VM publication.
