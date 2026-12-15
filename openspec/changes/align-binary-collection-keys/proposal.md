## Why

Binary asset IDs may come from different allocations or from different packet offsets. The VM compares the bytes. Native collection lookup selected handle equality, so a second copy could create another entry instead of updating the first. That changes both membership and the observable iteration order.

## What Changes

- Reuse the existing length-and-data equality operation only for statically typed binary keys and elements.
- Keep lookup, insertion order and shallow snapshots consistent with the VM.
- Capture one ordinary in-memory consumer and a fixed, independent numeric oracle.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `language-core`: define the binary key boundary of R19, including typed read-only lookups.

## Impact

Only the Cranelift collection comparison selector changes. Rebuild affected native binaries with the new compiler. No container migration, new APIs, C object change, ABI change, parser change or claim of global determinism.
