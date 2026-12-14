## Why

The build report counts files tracked by the loader, not the Wang sources it checked. A one-module package can report two or three sources depending on the presence of a lock. A three-module package using the embedded standard library can report just two.

## What Changes

Report the number of checked Wang source modules in the existing `source_files` field. Leave dependency resolution, watching, packaging and native retention unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `build-profiles`: define source count against the same checked graph as the entry ID.

## Impact

`crates/wang-cli/src/main.rs`, `crates/wang-cli/src/library_profile_tests.rs`, and `docs/packaging.md`. Only new pack reports change. Rebuild to regenerate them; no archive or JSON schema migration is needed.
