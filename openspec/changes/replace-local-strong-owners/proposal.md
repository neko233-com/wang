## Why

A local owner can be reset between iterations in the VM. Native assignment currently rejects even a fresh signed 64-bit Rc or Arc. Merely removing that rejection would leave cleanup bound to the initial SSA value and could release the wrong reference.

## What Changes

- Authorize exact local replacement sites for ordinary private synchronous functions on the default Windows x64 self-linker without plugins.
- Acquire the complete right-hand side while the old slot is live, release the displaced strong reference once and read the current slot on exit.
- Add a weak-observer fixture and static controls for lexical proof, rejection and emitted ownership operations.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ownership-memory`: normal lexical cleanup after a proved local strong replacement.

## Impact

Only the Win64 AOT proof and lowering, dedicated samples, tests and ownership documentation change. No syntax, checker admission, VM, C runtime, binary interface, shipped object or other target changes.
