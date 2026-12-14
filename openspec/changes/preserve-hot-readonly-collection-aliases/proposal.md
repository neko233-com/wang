## Why

An ordinary List and its ReadOnlyList view share storage on cold launch. Under source watch, a second push after a code-only reload produced lengths 2 and 1. The stale view silently reports old game state even though the candidate was accepted.

## What Changes

Preserve alias identity across the supported read-only collection contracts during VM migration. Keep a fresh candidate copy and reject incompatible populated views; do not change assignment, mutability, archive formats, or native execution.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hot-reload-modules`: preserve compatible collection views during hot graph migration.

## Impact

Only the VM migration cache in `crates/wang-core/src/interp.rs`, focused `hot_collection_views` integration tests, hot-reload documentation and this specification. No CLI or checker protocol changes.
