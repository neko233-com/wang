## Why

Game clients reading several small ranges in one shard currently pay a
full shard verification on every read, even from one admitted reader.

## Scope

Add a separate Rust-facing Win64 read session with one held payload
handle, fixed verification budget and explicit verification metrics.
Reuse only the exact still-held read-only/no-follow file. Recheck the
pinned catalog root and selected persisted page on each admitted range.
There is no CLI change, payload cache, writer, mapping, chunk verification,
global cache or default refresh. Source scope: local read implementation,
one local export, two virtual tests and one tiny Win64 fixtures path.
