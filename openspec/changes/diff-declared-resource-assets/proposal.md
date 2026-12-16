## Why

Incremental resource consumers need to distinguish a changed asset from an
unchanged peer sharing a rewritten shard, or from a same-content move.

## Scope

`PackDescriptor::resource_changes_to` computes deterministic metadata
changes between two already prepared or digest-pinned V2 descriptors.
No payload I/O, cache mutation, process, CLI, or active selection.
