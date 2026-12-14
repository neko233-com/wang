## Why

A moving-box clamp currently has to extract four floats and rebuild a vector for each comparison and selection. Add the minimal typed pair to keep its arithmetic and choices in checked vector operations.

## Scope

Use existing float32x4 values and int32x4 lane masks. Keep the scalar ordered-NaN contract, all current ABI and module boundaries, and the existing rules for other vector operations. No new public mask type or fallback.
