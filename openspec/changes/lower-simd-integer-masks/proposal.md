## Why

Game culling, grid checks and entity filters can evaluate four values at once. Today a typed int32x4 result must be unpacked lane by lane to use its predicate for an ordinary scalar branch, and integer selection cannot consume a comparison mask directly.

## What Changes

Add `Simd.LessInt32`, `Simd.SelectInt32` and `Simd.MaskBits` as one checked pipeline. Its integer and existing floating masks are interoperable without reshaping their lane contents. Native execution retains actual SIMD128 registers until the explicit compact mask. There is no new runtime asset, CPU feature requirement, storage or task calling convention.
