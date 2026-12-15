## Why

An integer one unit above a binary32 midpoint can first lose that unit in a binary64 execution carrier. The VM and native code then agree with one another but disagree with a direct integer cast. This is visible in a valid `Simd.Float32x4` constructor.

## What Changes

- Materialize checked integer literals at the requested floating width before using the common carrier.
- Observe direct scalar, vector and intentionally two-step conversions against independent integer bit patterns. Cover the boundary between a complete vector and the remaining scalar inputs.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `type-system-generics`: specify single rounding for existing integer literals whose checked context is float32.

## Impact

Large integer literals close to a binary32 tie may now produce the adjacent representable value. Rebuild native consumers for the correction. Store the input in a float64 slot first if that intermediate rounding was intentional. No new syntax, cast permission, archive format, layout or runtime object.
