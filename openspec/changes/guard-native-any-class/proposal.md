## Why

An erased value in native code does not by itself identify an instance. A class field read is lowered against the declared target's slot layout. Passing an unproved word through as the receiver is not evidence for that layout or for any text projected from it.

## What Changes

- Admit direct class construction and resolved reflective defaults through aliases of the same compiler value.
- Require exact, checked project keys for the actual class, explicit cast and result. An interface is eligible only through the concrete class's declared implementations.
- **Breaking for native builds:** refuse unsupported recoveries before object emission. Keep typed references across storage and call boundaries or explicitly use the VM.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `type-system-generics`: limit native class and interface recovery in the existing partial dynamic-cast contract.

## Impact

Only the Cranelift lowering and focused evidence change. No new syntax, checker behavior, VM, C, runtime object, persisted identity, layout, FFI or ABI change. Existing CLI, package and plugin policy remain in force. The change is not general native dynamic typing or a string-contract sign-off.
