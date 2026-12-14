## Why

Using a previous VM bundle as `--runtime` copies its entire old program before appending the new one. Reading only the last payload hides those obsolete bytes. A local rebuild measured 65,860 extra bytes and retained the previous source marker.

## What Changes

- Derive the runtime prefix from the same structural trailer parser used at startup. Remove contiguous earlier bundle payloads when reusing an existing bundle.
- Keep plain runtimes byte-for-byte. Refuse a recognized corrupt trailer or an empty runtime before staging a replacement.
- Compare direct and repeated packaging by bytes, not just by which payload is read last.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `wanglib-packaging`: a VM bundle contains only its runtime prefix and the latest payload/trailer.

## Impact

`crates/wang-cli/src/bundle.rs` and its unit tests, plus `docs/packaging.md`. No change to native builds, execution semantics, archive ABI or the existing trailer layout.
