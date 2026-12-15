## Why

Plain four-word copies cannot own an Arc. Copying the bits loses the retain; cleaning the value from the original declaration after an assignment releases the wrong instance. The smallest useful closure is a local value with a scalar and a real strong member, observed through a weak reference on both exits of a branch.

## What Changes

- Admit an ordinary, private non-generic record whose ordered fields are uint32 and Arc<int64>. Field and type names are immaterial.
- Prove construction, local copy, replacement, borrowed projection and lexical cleanup on checked syntax. Preserve value semantics, including self-assignment.
- Reject extraction, unowned storage, crossing a call boundary and all unaudited uses. Keep POD rows on a separate proof, regardless of matching dimensions.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ownership-memory`: scalar plus strong-member lifetime for local records only.
- `foundation`: distinguish checked private owner values from equal-width POD storage.

## Impact

Checked layout and use validation, VM values and scopes, Win64 Cranelift lowering, focused diagnostics and cross-backend fixtures. Logical size is not an ABI: no persistence, serialization, extern, suspended-frame or public handle contract. No new allocator or runtime exports.
