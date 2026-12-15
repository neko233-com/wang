## Why

The existing float32x4 memory operations validly require a full 16-byte window. A game loop ending with 0 through 3 useful values must either switch to its own scalar tail or pad its storage. It has no checked way to load the remaining binary32 words into the same vector register, or write back just those lanes without touching adjacent data.

## What Changes

Add explicit `Simd.LoadFloat32Tail` and `Simd.StoreFloat32Tail` with a checked byte offset and lane count 0..4. They preserve raw little-endian words, zero-fill a loaded vector's unused lanes, and leave all other bytes untouched on stores. The full-count path is still a real vector load/store. The new checked VM path and default Win64 x64 MSVC native path require neither padding nor a new CPU feature, C object, allocator, wire format, or public ABI.
