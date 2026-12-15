## Scope and semantics

Simd.PermuteInt32 and Simd.PermuteFloat32 each take one concrete vector and four literal selectors from 0 through 3. A destination lane holds the entire selected source lane. Indices may repeat. The vector evaluates once; selectors are checker operands represented by a private two-bits-per-lane descriptor in executable IR, never runtime values. Erasure, dynamic selectors, generic arbitrary casts, unsupported annotation/task roles and other native targets are not admitted.

The VM builds a new value using the four bounded checked indices. No floating operation runs, so the result retains signed zeros, subnormals and arbitrary NaN words. The source value is unchanged.

## Win64 lowering

The real default Win64 MSVC route uses an explicit little-endian view of the same incoming packed register as bytes. Its immediate consists of four contiguous runs [4*lane+0, 4*lane+1, 4*lane+2, 4*lane+3], keeping every selector in the first input. The packed shuffle uses the same SSA register for both internal inputs. The view back is explicit little-endian. The pinned x64 compiler recognizes full 32-bit lanes of the first input and emits the baseline SSE2 PSHUFD form; on hosts with AVX the same compiler may choose an equivalent encoding. Other byte permutations, mixed-source selectors and dynamic-mask ISA branches are not part of this feature.

Native lowering has no payload loads/stores, scalar lane sequence, boxing or runtime allocation. This does not newly admit effect annotations or prove application-wide absence of spills/allocations. No throughput improvement or machine encodings for other code are claimed.
