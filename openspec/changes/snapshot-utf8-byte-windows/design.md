## Design

The builtin takes a concrete checked byte buffer and signed bounds. Both
backends evaluate the owner, start, and end once from left to right; once they
are values, the operation checks the selected range against the owner's
current logical length. It creates only the owned text, not a Wang view.

The VM borrows the exact slice until validation and the text copy complete.
Cranelift reuses the existing aligned op12 stack descriptor and the strict
op6 text copy. Failure checks run after each operation. A failed range must
not reach op6 even if a failure hook returns. No pointer or descriptor is
published to source, retained across a source call, or stored in the result.

The decoder still validates the entire input call and keeps the same output
budget and pending-byte state. A split scalar still needs a small scratch
buffer and, when followed by contiguous bytes, text concatenation. This is
not a throughput, general no-allocation, or global view-lifetime claim.
