## Why

A caller can query the embedding library's version, but the old C initializer has no requested version or layout sizes and starts interpreting the config immediately. The managed wrapper already checks its version. Native hosts need a refusal in the library itself before it touches layout-dependent inputs.

## What Changes

- Add one checked v1 initializer and the distinct status 10. Keep existing v1 exports, status numbers, data layout and legacy initialization behavior.
- Test an independent Windows x64 C program against the shared library. Check module-local values, callback and string lifetimes, explicit release and caller-owned record bytes across engines.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `engine-runtime`: explicit host/library agreement before engine creation.

## Impact

The C header and the Rust ABI table gain an additive entry. Rust consumers matching every WangStatus variant must account for the new variant. An older v1 DLL without the symbol does not support checked initialization. No new archive format, record format, foreign function lowering, managed binding or sandbox policy.
