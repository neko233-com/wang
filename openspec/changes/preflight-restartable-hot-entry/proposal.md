## Why

A checked Wang project can be a library. Replacing a running application with one can commit the wrong generation, run its initializers and report success before the restart fails.

## What Changes

- Preflight the pending application's entry before invoking the installation transaction.
- Apply the same argument shape rule to cold VM runs without affecting explicit hosted library loads.
- Exercise rejection, recovery and project ownership in the same VM.

## Capabilities

### Modified Capabilities
- `hot-reload-modules`: restartable VM publication and hosted-library separation.

## Impact

Confined to `crates/wang-core/src/interp.rs`, its focused `hot_entry_recovery` integration target, `docs/hot-reload.md` and this specification. No artifact format, ABI, native execution or language syntax changes.
