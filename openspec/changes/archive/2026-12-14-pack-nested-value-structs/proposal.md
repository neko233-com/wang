## Why

A value record cannot currently embed a float32 pair, even when its three total words fit the proven 16-byte native/VM register carrier. Layout queries hardcode one word per immediate field and cannot describe an embedded record.

## What Changes

Allow immutable nested value structs with one to four total int32/float32 leaves. Derive checked contiguous slots once for VM construction, native construction, field reads and layout queries. Keep class/reference storage and external ABI unsupported. Reject cycles and excessive shape before execution.

## Capabilities

### Modified Capabilities

- `type-system-generics`: bounded nested by-value storage.

## Impact

Checker and logical layout, typed constructor/field plans, the existing VM and Cranelift value carriers and `wang layout` JSON. No new grammar, runtime allocation, FFI, task or collection ABI.
