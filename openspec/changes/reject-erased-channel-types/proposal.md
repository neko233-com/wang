## Why

Wang channel values carry an opaque runtime handle, not their checked payload type. Static checking accepted recovery of a typed channel from an erased expression, even though no runtime check could establish its payload contract.

## What Changes

- Refuse restoration of a checked channel payload contract from an erased value before execution or packaging.
- Preserve typed aliases, nominal payload identity, and one-way erasure. Do not add a dynamic channel payload type tag or a new receive API.
- Keep the VM's cast adapter fail-closed for checked erased channel destinations.

## Capabilities

### Modified Capabilities

- `coroutines`: narrow the static channel erasure contract.

## Impact

Checker, the corresponding VM cast backstop and native typed identity/one-way erasure, with no runtime C, scheduler, payload, layout or archive format changes.
