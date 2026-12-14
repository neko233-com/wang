## Why

The VM and native runtime accepted arbitrary atomic order strings without validating them. Native code lost the fourth CAS operand and used an unsynchronized plain bool load.

## What changes

- Existing int64/bool atomic operations validate the exact order and use it on the VM and Windows x64.
- Native lowering passes all evaluated operands into a private ordered bridge; no public API or generic syscall ABI change.
- Preserve existing signatures, storage behavior, wrapping arithmetic and error envelopes.

## Capabilities

### Modified Capabilities

- `stdlib-sync`: enforce the order matrix, CAS failure derivation and rejected input.

## Impact

VM sync builtin dispatch, Windows MSVC sync runtime and asset regeneration, std.sync documentation and tests. Other native platforms, synchronization primitives, scheduling, and object lifetime are outside this change.
