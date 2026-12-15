## Why

Existing SIMD128 signed comparison and whole-lane selection can express an integer bound, but callers have to spell and audit each mask. Atlas sampling needs four independent coordinates clamped the same way as a short scalar remainder without changing the library's checked copy bounds.

## What changes

Add explicit checked Simd.MinInt32, Simd.MaxInt32 and Simd.ClampInt32 on concrete int32x4 values. Keep signed ordering and eager operand order. Define clamp as min(max(value, lo), hi), including the high argument for an inverted lane. No existing caller or bound-refusal policy changes.

## Impact

Ordinary typed VM and existing native SIMD admission. The default Win64 gate checks packed compare and selection without requiring SSE4.1. No C/ABI, allocation or memory operation in the new arithmetic, and no new acceptance under effect annotations, unsupported contexts or architectures.
