## Why

Packed int32 windows currently require a full 16 bytes. At a variable-length packet or small gameplay update, the last one to three words cannot use the same packed math without an explicit scalar path or a padded copy.

## What changes

Add checked Simd.LoadInt32Tail and Simd.StoreInt32Tail using the existing logical prefix checks. Support byte-granular offsets and counts zero through four, zero inactive lanes, and retain all bytes outside the chosen store prefix. Do not change any caller, full window, Float32 semantics, Simd permission, or pruning.

## Impact

Ordinary checked VM and default Win64 AOT only for the new native scope, inheriting the existing tail guard. The path uses raw int32 words and no new objects, floating conversion, effect admissions, C symbols or ABI.
