## Why

A watcher can offer a checked program, but that alone is not a commit receipt.
An embedding owner also needs stable scalar dispatch after renames and a way
to prevent out-of-order offers from changing the installed service.

## What Changes

- Add an opt-in serial Rust session over one closed, caller-trusted UTF-8 snapshot.
- Bind local wsym1 IDs to functions in the very same checked graph.
- Accept compatible replacements once, against the actual installed base.
- Keep disk/Git identity queries, ordinary VM loads and archive behavior separate.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: trusted in-memory service generations.

## Impact

Only wang-core. No CLI, native export, archive format, watch protocol,
background worker, disk input or default-mode change.
