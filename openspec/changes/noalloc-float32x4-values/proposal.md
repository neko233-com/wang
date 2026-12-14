## Why

The checked NoAlloc boundary rejects by-value float32x4 even in a normal numeric loop that never uses the Wang arena.

## What changes

Allow checked register-only float32x4 in NoAlloc proofs. Preserve every existing memory, call-target and other-effect boundary and demonstrate the existing allocation meter with an allocating control.

## Capabilities

### Modified Capabilities

- `effect-contracts`: admit checked by-value float32x4 without relaxing buffer or other effect rules.

## Impact

The effect checker, documentation and Windows regression. No runtime, instrumentation, public API or ABI changes.
