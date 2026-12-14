## Why

A rejected hot global was chosen by hash traversal and lacked a source span. A host receiving an error for `score` could not tell which module to correct.

## What Changes

Use the existing checked order for retained value migration and attach the candidate declaration to its error. Include short locations in schema rejection summaries. No new API or ABI layout.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: deterministic retained-global rejection and source attribution.

## Impact

The VM load and safe-point paths in `crates/wang-core/src/interp.rs`, a linked integration consumer in `crates/wang-embed/tests/hot_migration_order.rs`, and `docs/hot-reload.md`. No new archive format, watcher, AOT or runtime object change.
