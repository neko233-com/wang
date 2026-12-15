## Why

A save can cross both a rename-only release and a release adding required IDs. Ordinary import can read the rename but produces an object, not exact intermediate writer bytes. The adjacent migration correctly refuses rename-only inputs. Pairwise checking also loses the last active wire type after an untyped tombstone.

## What Changes

Add an explicit, bounded Rust migration route over checked WNGR1 declarations. No implicit step discovery or application to a VM.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `portable-records`: PR6 selects and validates a complete route and publishes only the final bytes.

## Impact

`crates/wang-core/src/record.rs`, `crates/wang-core/tests/f4_portable_records.rs`, `docs/portable-records.md` and this capability only. P0 schema, not hot reload, CLI, network authentication, storage durability, a new C symbol or a format change.
