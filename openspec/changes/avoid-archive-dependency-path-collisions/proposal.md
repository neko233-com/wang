## Why

A legal project can compile and run from source but emit a library that the same compiler rejects. The project may import `deps/pkg0/main.wang` locally and import a path package with entry `main.wang`. Today the encoder also calls the package entry `deps/pkg0/main.wang`. The cold reader correctly reports `E_ARCHIVE_DUPLICATE`.

## What Changes

- Reserve prefixes already used by checked local modules before assigning synthetic package names.
- Keep local names, module order, dependency-relative layout and checked links. Preserve ABI, strict duplicate checking and the separate provenance encoder.
- Rebuild affected artifacts with `wang build . --mode lib -o out/app.wanglib`. No source rename or loader downgrade is necessary.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `wanglib-packaging`: avoid collisions between real local paths and generated dependency prefixes.

## Impact

Only the ordinary archive name allocator in `crates/wang-core/src/wanglib.rs` and its focused integration test `crates/wang-core/tests/archive_module_paths.rs`. This also applies to consumers of the same encoded bytes; there is no change to deployment policy, watch behavior, source checking or runtime execution.
