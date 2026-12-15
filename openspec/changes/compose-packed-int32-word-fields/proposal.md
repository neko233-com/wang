## Why

Four contiguous int32 rows can already be moved as a packed value, compared, selected by lane truth and reported as a bitmap. Updating flag fields or shifting all four words still requires extracting individual lanes.

## What changes

Add explicit checked int32x4 AND, OR, XOR, NOT, per-bit selection and three same-count immediate shifts. Keep whole-lane selection, float rules and Simd authority intact. The evidence uses an ordinary word-flags kernel; this change does not modify the SoA or binary libraries.

## Impact

Wang VM and default Win64 AOT ordinary synchronous code. No new C symbols, assets, layouts, scalar operators, dynamic counts, effect authority or platform claims.
