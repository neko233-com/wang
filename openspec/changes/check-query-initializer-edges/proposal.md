## Why

A synchronous query can read a required global through its named predicate
or transform while the global is still waiting for initialization. In the
other direction, a legitimate read of the default of a byte-buffer global
gets an empty buffer in the VM but a zero slot in native code.

## What Changes

- Follow resolved calls made by checked sequence queries during initialization.
  Move the required declaration earlier or defer the query to entry if a read
  could observe an uninitialized value.
- Materialize the existing empty byte-buffer default before explicit native
  initialization, including for a later slot with an explicit initializer.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `language-core`: required global reads and the default of a byte-buffer slot.

## Impact

The shared checker, Cranelift global setup, language reference, checker tests
and one ordinary Wang consumer. No grammar, public API, wire format, runtime
C, capability or loader change.
