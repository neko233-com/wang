## Why

Fixed-width shifts are listed in P0 numeric rules but have no checked source entry point. Packed state fields, flags and word encodings need repeatable left truncation and right signedness without depending on machine shift-count masks.

## What Changes

Add explicit Math.ShiftLeft and Math.ShiftRight calls for concrete scalar integer widths and in-range integer literal counts. Preserve the input width before any result promotion. Share the checked descriptor between the VM and Cranelift, with no new lexer tokens, public native ABI, or C object.

The first slice does not implement dynamic counts, shift syntax or compound assignment, bitwise operators, SIMD shifts, new task/effect proofs, or full P0 numbers.
