## Why

Let a developer bound the whole logical resource pack as well as each shard
before touching the store or reading payloads.

## Scope

Optional Win64 `wang resource-pack --max-pack-bytes <positive decimal u64>`
and typed Rust admission. This includes retained logical payload, not metadata,
old snapshots, filesystem allocation, scratch, or free-space reservation.
No changes to default behavior, partitioning, or pack/output formats.
