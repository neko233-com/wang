## Why

The desktop CLI treats archive timestamps as version identity. Touching an identical archive restarts its running program and resets ordinary state. An atomically copied, changed archive can instead remain invisible when the copy preserves its timestamp.

## What Changes

Use observed content for `wang run <file>.wanglib --watch`. Keep the existing poll cadence and transaction, including all archive and schema checks.

## Scope

The CLI archive watcher and its internal reading helper only. No source watcher, native host, embed interface, mobile target, or archive wire format change.
