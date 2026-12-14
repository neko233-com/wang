## Why

A checked Point already has a logical 12 byte value layout but cannot be stored as tightly packed array elements. The existing dynamic Array/List machinery uses generic slots, which are not the requested contiguous record footprint.

## What Changes

- Admit one immutable explicitly sized local array of a previously supported nominal POD record in an ordinary synchronous function.
- Use the same checked stride, initialization and index plan in the VM and default Win64 PE.
- Keep whole array values, mutable arrays, general containers and owning/erased/public ABI boundaries out.
- Prove actual payload and allocation behavior with VM, archive and fresh Win64 PE tests.

## Capabilities

### Modified Capabilities

- `foundation`: bounded packed local record arrays.

## Impact

One narrow source use of existing fixed array syntax, checked local plan, VM numeric arena and Cranelift stack access. No class, ownership, persistent schema, FFI, archive or public object layout changes.
