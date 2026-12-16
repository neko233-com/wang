## Why

Consume an audio, mesh, or other asset subrange without allocating it all
or repeating catalog admission and whole-shard verification for each chunk.

## Scope

`LocalResourceReader::open_asset_stream` is an opt-in Win64 Rust API for
a caller-pinned V2 receipt; it returns a standard `Read` over one range.
No CLI, writer, decompressor, unpinned path, or format/default change.
