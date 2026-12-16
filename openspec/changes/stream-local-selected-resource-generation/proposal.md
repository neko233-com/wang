## Why

Read a selected asset from a known in-process resource generation without
buffering the whole range or reopening siblings or an ambient selector.

## Scope

`LocalPartitionSelection::open_asset_stream` binds the caller's expected
local generation and index digest. It reuses the bounded same-handle Rust
stream. No CLI, persistent selection, publisher or change to existing reads.
