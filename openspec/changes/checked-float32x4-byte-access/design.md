## Design

One typed SIMD memory descriptor selects vector element type and read/write direction and specifies a sixteen-byte width. Both implementations evaluate already checked operands left to right before access. VM treats the byte buffer as raw little-endian words and reads a value copy. Cranelift uses one unaligned F32X4 load/store with little-endian flags and the same full-bounds check used for integer vectors. Negative offsets, insufficient bytes, nil storage and wrong vector representations cannot reach the memory instruction.

The raw memory operations do not use a float64 intermediary. NaN canonicalization at an explicit scalar numeric operation remains unchanged; a load directly stored at another address preserves all bits. Only bytes are accepted in this tranche, not arbitrary pointer, Any or memview. Existing collection/field/async/extern restrictions for float32x4 are unchanged.
