## Why

One resource pack deliberately limits both metadata and group count. Games
need explicit stable subdivisions without turning one pack into an unbounded
catalog or moving assets automatically when another group changes.

## Scope

A bounded independently pinned partition index and optional local
read-only Rust composition. Existing child V2 receipts, V1 catalogs and
one-shot behavior are unchanged. No CLI, writer, update, install pointer,
format migration or filesystem index loader.
