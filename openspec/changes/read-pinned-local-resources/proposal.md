## Why

The explicit local asset writer emits digest-pinned immutable snapshots. A
consumer should be able to recover an exact range without constructing an
unchecked shard source or acquiring the writer. Large logical offsets must
not imply large validation fixtures.

## Scope

Add an explicit Win64 cooperating-local reader and resource-read command.
Reuse exact V2 receipt authority plus the selected V1 catalog page and payload
identity. No active pointer, installation, output paths, writer or other OS
support. Verification budget is separate from the returned byte count.
