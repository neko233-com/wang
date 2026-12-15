## Why

Reordering vector components or repeating one lane currently requires scalar extract/rebuild or a byte buffer. That makes ordinary game axis swizzles awkward and risks losing raw binary32 words through numerical observation.

## What Changes

Add checked Simd.PermuteInt32 and Simd.PermuteFloat32 for one packed operand and four literal lane selectors. A destination can reorder or repeat any source lane, without numerical conversion.

## Impact

The result remains by value. VM and default Windows x64 use the same checked same-vector selectors. No new runtime object, public ABI, effect permission, dynamic mask, or other native platform claim is added.
