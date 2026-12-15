## Why

Four signed int32 terrain or spatial deltas can total more than one int32 word. The existing packed operations return lane-width values; callers must otherwise extract and widen four lanes to compute a correct region total.

## What changes

Add the checked unary Simd.SumWideInt32, with one concrete int32x4 operand and an exact signed int64 result. Preserve the existing SIMD capability boundary. Win64 AOT performs the reduction in packed registers and extracts the sum once.

## Impact

Ordinary checked VM and default Win64 AOT. No changed caller, existing SIMD operation, logical window, effect annotation admission, capability, runtime asset or ABI. Hosted and other native backends are not added by this change.
