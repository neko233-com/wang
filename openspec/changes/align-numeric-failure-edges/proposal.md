## Why

Runtime-produced NaN makes ordered comparisons fail in the VM, but Cranelift returned false and ran later statements. Division-by-zero and signed division overflow also used duplicate policies.

## What Changes

- Share a numeric operation plan for ordered float relations and integer quotient/remainder.
- Route unordered relational comparisons to the established diagnostic in both backends. Keep IEEE comparison for equality, inequality, infinities, and signed zero.
- Drive zero-divisor and signed minimum/-1 handling from the common plan without introducing another backend.

## Impact

W2 IR, VM, Cranelift and focused fixtures. No syntax, native runtime ABI, or effect proof changes. No general exception unwinding claim.
