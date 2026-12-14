## Design

Calculate immutable layouts on the checked project. Each field has a typed interval in the existing four packed 32-bit words. An inline child contributes its entire interval, with its own checked layout fingerprint. Constructors evaluate declaration slots once in order, then copy the selected words; projections return scalars or copy a fresh zero-padded vector. VM and Cranelift consume identical slots; neither caches a transient loader key across project replacement.

Physical layout is logical little-endian size and alignment, not a C ABI or serialization contract. Flat hashes remain bit-for-bit stable; nested hashes incorporate child layout, excluding transient module ordinals. Limit nesting depth to 16 and leaf count to four; detect direct and indirect cycles. No allocation fallback or pointer representation. Existing references, class fields, collections, globals, boxing, FFI and async storage restrictions stay in place.
