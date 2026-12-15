## Why

Native `--prune=lib` matches the file stem of every `src/lib.wang`. A dependency key by itself may match no file. Neither can exclude just one of two same-named packages while retaining the other package's observable initialization.

## What Changes

- Accept `--prune=pkg:KEY` for an exact direct source package import after successful checking.
- Resolve one checked owner, refuse unprovable cuts, and bind the exact selector separately in the object-cache key.
- Report the exclusion reason alongside existing native module decisions.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `module-gating`: explicit native pruning by checked package edge, separately from authorization and legacy names.

## Impact

Cranelift native planning, CLI arguments and retention evidence only. No changes to dependency fetching, locks, VM policy, archive format, native assets or engine ABI.
