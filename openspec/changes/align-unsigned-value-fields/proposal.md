## Why

Game data needs unsigned masks and 64-bit counters. A four-word register is not enough evidence that a field has the correct sign, alignment or storage. A signed projection changes the meaning of bit 31, and computing offsets from leaf counts alone misplaces a counter after a 32-bit field.

## What Changes

- Add checked uint32 scalar and constant-index fixed fields and uint64 scalar fields to small ordinary value records.
- Compute natural field and child offsets, preserve 64-bit values and zero padding on construction and projection.
- Refuse implicit narrowing and unsupported places, including packed rows requiring eight-byte alignment.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `foundation`: bounded field placement, logical size and storage alignment.
- `language-core`: unsigned initialization, projection and placement limits.

## Impact

Shared checker, layout, constructor and field IR, VM and Cranelift lowering. No change to the four-word internal value carrier, external ABI, archive schema or reflection surface. Existing four-byte layouts keep their fingerprints.
